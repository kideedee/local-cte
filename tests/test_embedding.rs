//! Embeddings against the Python-generated fixture (design R8), cache keys and the int8 form.
use context_engine::embedding::{self, Embed, Embedder};
use serde_json::Value;
use std::path::PathBuf;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/embeddings.json")).unwrap()
}

fn models() -> PathBuf {
    std::env::var("CONTEXT_ENGINE_MODELS").map_or_else(
        |_| PathBuf::from(std::env::var("HOME").unwrap()).join(".context-engine/models"),
        PathBuf::from,
    )
}

#[test]
fn cache_keys_and_int8_equal_python() {
    let f = fixture();
    for k in f["keys"].as_array().unwrap() {
        let (m, h, want) = (k[0].as_str().unwrap(), k[1].as_str().unwrap(), &k[2]);
        assert_eq!(embedding::key(m, h), want.as_str().unwrap(), "{m} {h}");
    }
    for c in f["int8"].as_array().unwrap() {
        let v: Vec<f32> = c[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap() as f32)
            .collect();
        let want: Vec<i64> = c[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_i64().unwrap())
            .collect();
        let got: Vec<i64> = embedding::to_int8(&v).iter().map(|&x| x as i64).collect();
        assert_eq!(got, want);
    }
}

/// Needs the real qwen3 model in the shared model dir; skipped (with a note) when it is absent.
#[test]
fn embeddings_match_python() {
    let f = fixture();
    let name = f["model"].as_str().unwrap();
    if !embedding::available_in(&models(), name) {
        eprintln!("skipped: {name} not in {}", models().display());
        return;
    }
    let e = Embedder::load(&models(), name, 4).unwrap();
    let mut worst = 1.0f32;
    for q in [true, false] {
        let rows: Vec<&Value> = f["texts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t[1].as_bool() == Some(q))
            .collect();
        let texts: Vec<String> = rows.iter().map(|t| t[0].as_str().unwrap().into()).collect();
        let got = e.embed(&texts, q).unwrap();
        assert_eq!(got.len(), rows.len());
        for (g, r) in got.iter().zip(&rows) {
            let want: Vec<f32> = r[2]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(g.len(), want.len());
            let cos: f32 = g.iter().zip(&want).map(|(a, b)| a * b).sum();
            worst = worst.min(cos);
            assert!(cos >= 0.99, "cosine {cos} for {:?}", r[0]);
        }
    }
    eprintln!("worst cosine {worst}");
}
