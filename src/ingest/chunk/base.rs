//! What every chunker returns: the `Chunk` struct, and splitting text into lines the same way everywhere.

#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub start: usize, // 1-based inclusive line range in the source file
    pub end: usize,
    pub kind: String,           // code / doc / api
    pub symbol: Option<String>, // qualified name, heading path or `METHOD /path`
    pub text: String, // what gets indexed (the source lines, except for OpenAPI operations)
}

pub fn split_lines(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.len() > 1 && lines.last() == Some(&"") {
        lines.pop();
    }
    lines
}
