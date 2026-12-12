mod common;
use anyhow::Result;
use common::{git, repo};
use context_engine::config::{self, Repo};
use context_engine::embedding::{self, Embed};
use context_engine::ingest::embed;
use context_engine::ingest::sync::{State, Syncer};
use context_engine::store;
use rusqlite::Connection;
use sha1::{Digest, Sha1};
use std::path::Path;
use std::sync::Mutex;

struct Fake {
    texts: Mutex<Vec<String>>,
}

impl Embed for Fake {
    fn name(&self) -> &str {
        "fake"
    }

    fn embed(&self, texts: &[String], _query: bool) -> Result<Vec<Vec<f32>>> {
        self.texts.lock().unwrap().extend_from_slice(texts);
        Ok(vec![vec![1.0, 0.0, 0.0, 0.0]; texts.len()])
    }
}

fn setup(tmp: &Path, files: &[(&str, String)]) -> (Vec<Repo>, Connection, Connection) {
    let r = repo(tmp, "r", files);
    git(&r, &["add", "-A"]);
    let repos = vec![Repo {
        name: "r".into(),
        path: r.to_string_lossy().into(),
    }];
    let db = store::connect_at(&tmp.join("i.db"), true).unwrap();
    let cache = store::connect_cache_at(&tmp.join("c.db")).unwrap();
    (repos, db, cache)
}

fn sync(repos: &[Repo], db: &Connection, full: bool) {
    Syncer::new().sync_all(&Mutex::new(State::default()), repos, db, None, full);
}

#[test]
fn test_only_changed_chunk_is_embedded_and_cache_survives_reindex() {
    let tmp = tempfile::tempdir().unwrap();
    let body: String = (0..5)
        .map(|i| {
            format!("  void m{i}() {{\n")
                + &(0..70)
                    .map(|j| format!("    int v{j} = {i};\n"))
                    .collect::<String>()
                + "  }\n"
        })
        .collect();
    let (repos, db, cache) = setup(tmp.path(), &[("A.java", format!("class A {{\n{body}}}\n"))]);
    let emb = Fake {
        texts: Mutex::new(vec![]),
    };
    sync(&repos, &db, false);
    let n = store::chunk_sig(&db).unwrap().0 as usize;
    assert!(n >= 3 && embed::embed_pass(&db, &cache, &repos, &emb).unwrap() == n);
    assert_eq!(store::vector_count(&cache).unwrap() as usize, n);
    assert_eq!(embed::embed_pass(&db, &cache, &repos, &emb).unwrap(), 0); // nothing queued
    let f = Path::new(&repos[0].path).join("A.java");
    let text = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, text.replacen("v3 = 2;", "v3 = 99;", 1)).unwrap();
    sync(&repos, &db, false);
    emb.texts.lock().unwrap().clear();
    assert_eq!(embed::embed_pass(&db, &cache, &repos, &emb).unwrap(), 1); // edit one method -> one chunk
    assert_eq!(emb.texts.lock().unwrap().len(), 1);
    sync(&repos, &db, true); // reindex: new chunk ids, same hashes
    assert_eq!(embed::embed_pass(&db, &cache, &repos, &emb).unwrap(), 0);
    assert_eq!(store::prune_vectors(&cache, 30).unwrap(), 0);
}

#[test]
fn test_prune_keeps_vectors_still_in_use_after_a_long_break() {
    let tmp = tempfile::tempdir().unwrap();
    let (repos, db, cache) = setup(
        tmp.path(),
        &[
            ("A.java", "class A { void a() {} }\n".into()),
            ("B.java", "class B { void b() {} }\n".into()),
        ],
    );
    let emb = Fake {
        texts: Mutex::new(vec![]),
    };
    sync(&repos, &db, false);
    embed::embed_pass(&db, &cache, &repos, &emb).unwrap();
    std::fs::remove_file(Path::new(&repos[0].path).join("B.java")).unwrap();
    sync(&repos, &db, false); // B's vector is no longer needed
    cache
        .execute("UPDATE vectors SET last_used='2000-01-01'", [])
        .unwrap(); // daemon was off for a long time
    // only B's vector goes
    assert_eq!(
        embed::prune(&db, &cache, Some(&emb as &dyn Embed)).unwrap(),
        1
    );
    assert_eq!(store::vector_count(&cache).unwrap(), 1);
}

/// Python swaps the pinned revision in `MODEL_SPECS`; here the specs are constants, so the key is checked against its
/// definition with the pinned and with another revision.
#[test]
fn test_cache_key_changes_with_the_pinned_revision() {
    let rev = embedding::spec(config::MODEL).unwrap().revision;
    let sha = |s: String| hex::encode(Sha1::digest(s.as_bytes()));
    let k = embedding::key(config::MODEL, "abc");
    assert_eq!(k, sha(format!("{}@{rev}\nabc", config::MODEL)));
    assert_ne!(k, sha(format!("{}@other\nabc", config::MODEL))); // new weights never reuse cached vectors
    assert_ne!(k, embedding::key("multilingual-e5-small", "abc"));
}
