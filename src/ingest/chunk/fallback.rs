//! Line-window chunking (60 lines, 10 overlap) for files no other chunker handles.
use super::base::{Chunk, split_lines};
use crate::config;

pub fn chunk(text: &str, kind: &str) -> Vec<Chunk> {
    let lines = split_lines(text);
    let (mut out, mut a) = (vec![], 0);
    loop {
        let b = (a + config::WIN).min(lines.len());
        out.push(Chunk {
            start: a + 1,
            end: b,
            kind: kind.into(),
            symbol: None,
            text: lines[a..b].join("\n"),
        });
        if b >= lines.len() {
            return out;
        }
        a = b - config::OVERLAP;
    }
}
