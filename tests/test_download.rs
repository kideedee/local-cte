//! `download-models`: files stream to a temporary name and are renamed on success (local HTTP server, no real download).
use context_engine::embedding::{available_in, download_from};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const MODEL: &str = "multilingual-e5-small";

/// Serves 1000 bytes per file; while `drop_early` is set it sends the headers and 100 bytes, then closes the connection.
fn serve(drop_early: Arc<AtomicBool>, hits: Arc<AtomicUsize>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            assert!(
                req.starts_with("GET /intfloat/multilingual-e5-small/resolve/"),
                "{req}"
            );
            hits.fetch_add(1, Ordering::SeqCst);
            let body = vec![7u8; 1000];
            let _ = s
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n");
            let _ = s.write_all(if drop_early.load(Ordering::SeqCst) {
                &body[..100]
            } else {
                &body
            });
        }
    });
    base
}

#[test]
fn test_download_interrupted_leaves_no_final_file_and_rerun_downloads_again() {
    let tmp = tempfile::tempdir().unwrap();
    let (drop_early, hits) = (
        Arc::new(AtomicBool::new(true)),
        Arc::new(AtomicUsize::new(0)),
    );
    let base = serve(drop_early.clone(), hits.clone());
    let err = download_from(tmp.path(), MODEL, &base).unwrap_err();
    eprintln!("{err:#}");
    let files = |d: &std::path::Path| -> Vec<String> {
        walk(d)
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    };
    assert!(files(tmp.path()).is_empty(), "{:?}", files(tmp.path())); // no final file, no temporary leftover
    assert!(!available_in(tmp.path(), MODEL));
    drop_early.store(false, Ordering::SeqCst);
    download_from(tmp.path(), MODEL, &base).unwrap();
    assert!(available_in(tmp.path(), MODEL));
    assert_eq!(hits.load(Ordering::SeqCst), 1 + 2); // the failed first file again, then the tokenizer
    assert_eq!(
        std::fs::read(tmp.path().join(MODEL).join("onnx/tokenizer.json"))
            .unwrap()
            .len(),
        1000
    );
    download_from(tmp.path(), MODEL, &base).unwrap(); // complete files are not fetched again
    assert_eq!(hits.load(Ordering::SeqCst), 3);
}

fn walk(d: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(d).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(walk(&e.path()));
        } else {
            out.push(e.path());
        }
    }
    out
}
