//! Source code chunking with tree-sitter (cAST style): a node of <= 150 lines is one unit, bigger nodes are split
//! recursively by children, adjacent units are merged up to 150 lines. Each chunk gets a qualified symbol.
use super::base::{Chunk, split_lines};
use crate::config;
use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use tree_sitter::{Node, Parser};

/// (start_row, end_row, symbol)
type Span = (usize, usize, Option<String>);

/// (start_row, end_row, symbol, is_comment)
type Atom = (usize, usize, Option<String>, bool);

pub(crate) fn parser(grammar: &str) -> Result<Parser> {
    let lang = match grammar {
        "java" => tree_sitter_java::LANGUAGE.into(),
        g => bail!("no tree-sitter grammar compiled in for {g}"),
    };
    let mut p = Parser::new();
    p.set_language(&lang).context("load tree-sitter grammar")?;
    Ok(p)
}

fn rows(n: Node) -> (usize, usize) {
    let (s, e) = (n.start_position(), n.end_position());
    (s.row, e.row - usize::from(e.column == 0 && e.row > s.row))
}

/// Defined name of a declaration / definition node (class, method, ...), else None.
fn name(n: Node, src: &[u8]) -> Option<String> {
    let k = n.kind();
    if k.ends_with("_declaration") || k.ends_with("_definition") || k.ends_with("_item") {
        let x = n.child_by_field_name("name")?;
        return Some(String::from_utf8_lossy(&src[x.byte_range()]).into_owned());
    }
    None
}

fn error_lines(n: Node, acc: &mut BTreeSet<usize>) {
    if n.kind() == "ERROR" || n.is_missing() {
        acc.extend(n.start_position().row..=n.end_position().row);
    } else if n.has_error() {
        for i in 0..n.child_count() {
            if let Some(c) = n.child(i) {
                error_lines(c, acc);
            }
        }
    }
}

/// Flatten to units of <= CHUNK_MAX lines, in file order.
fn atoms(node: Node, src: &[u8], stack: &[String], inherit: &Option<String>, out: &mut Vec<Atom>) {
    for i in 0..node.child_count() {
        let Some(c) = node.child(i) else {
            continue;
        };
        let (s, e) = rows(c);
        let nm = name(c, src).filter(|n| !n.is_empty());
        let sym = match &nm {
            Some(n) => Some([stack, std::slice::from_ref(n)].concat().join(".")),
            None => inherit.clone(),
        };
        if e - s < config::CHUNK_MAX {
            out.push((s, e, sym, c.kind().contains("comment")));
        } else if c.child_count() > 0 {
            let inner = match &nm {
                Some(n) => [stack, std::slice::from_ref(n)].concat(),
                None => stack.to_vec(),
            };
            atoms(c, src, &inner, &sym, out);
        } else {
            // shortcut: a single huge token (string / comment) is cut at CHUNK_MAX lines
            let mut a = s;
            while a <= e {
                out.push((a, (a + config::CHUNK_MAX - 1).min(e), sym.clone(), false));
                a += config::CHUNK_MAX;
            }
        }
    }
}

/// Attach a comment (javadoc) to the declaration right after it, when the pair still fits.
fn glue_comments(mut atoms: Vec<Atom>) -> Vec<Atom> {
    let mut out = vec![];
    for i in 0..atoms.len() {
        let (s, e, _, com) = atoms[i];
        if com
            && i + 1 < atoms.len()
            && atoms[i + 1].0 <= e + 1
            && atoms[i + 1].1 + 1 - s <= config::CHUNK_MAX
        {
            atoms[i + 1].0 = s;
        } else {
            out.push(atoms[i].clone());
        }
    }
    out
}

/// Chunks, or None when the parse is too broken (caller falls back to line windows).
pub fn chunk(text: &str, grammar: &str, kind: &str) -> Result<Option<Vec<Chunk>>> {
    let tree = parser(grammar)?
        .parse(text, None)
        .context("tree-sitter parse")?;
    let root = tree.root_node();
    let lines = split_lines(text);
    if root.has_error() {
        let mut bad = BTreeSet::new();
        error_lines(root, &mut bad);
        if bad.len() as f64 > config::ERR_RATIO * lines.len() as f64 {
            return Ok(None);
        }
    }
    let mut all = vec![];
    atoms(root, text.as_bytes(), &[], &None, &mut all);
    let (mut out, mut cur): (Vec<Span>, Option<Span>) = (vec![], None);
    for (s, e, sym, _) in glue_comments(all) {
        if cur
            .as_ref()
            .is_some_and(|c| e + 1 - c.0 > config::CHUNK_MAX)
        {
            out.extend(cur.take());
        }
        match cur.as_mut() {
            Some(c) => {
                c.1 = e;
                c.2 = c.2.take().or(sym);
            }
            None => cur = Some((s, e, sym)),
        }
    }
    out.extend(cur);
    let chunks: Vec<Chunk> = out
        .into_iter()
        .map(|(s, e, sym)| Chunk {
            start: s + 1,
            end: e + 1,
            kind: kind.into(),
            symbol: sym,
            text: lines[s.min(lines.len())..(e + 1).min(lines.len())].join("\n"),
        })
        .collect();
    Ok((!chunks.is_empty()).then_some(chunks))
}
