//! Snippet of a chunk hit: up to 3 lines of the chunk that contain the most query tokens (else its first lines).
use crate::text::fold;
use crate::{config, sources};

/// Lines a..b (1-based) of the file: the best `SNIPPET_LINES` lines with query-token hits, in file order.
pub fn snippet(path: &str, toks: &[String], a: i64, b: i64) -> String {
    let Some(text) = sources::read_text(path, None) else {
        return String::new();
    };
    let (from, to) = ((a - 1).max(0) as usize, b.max(0) as usize);
    let lines: Vec<&str> = text
        .split('\n')
        .skip(from)
        .take(to.saturating_sub(from))
        .collect();
    let want: Vec<&String> = toks.iter().filter(|t| t.chars().count() >= 3).collect();
    let hits: Vec<usize> = lines
        .iter()
        .map(|l| {
            let f = fold(l);
            want.iter().filter(|t| f.contains(t.as_str())).count()
        })
        .collect();
    let mut top: Vec<usize> = (0..lines.len()).filter(|&i| hits[i] > 0).collect();
    top.sort_by_key(|&i| (std::cmp::Reverse(hits[i]), i));
    top.truncate(config::SNIPPET_LINES);
    if top.is_empty() {
        // vector-only hit: chunk head
        top = (0..lines.len())
            .filter(|&i| !lines[i].trim().is_empty())
            .take(config::SNIPPET_LINES)
            .collect();
    }
    top.sort();
    top.iter()
        .map(|&i| {
            format!(
                "{}: {}",
                a + i as i64,
                lines[i].trim().chars().take(200).collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
