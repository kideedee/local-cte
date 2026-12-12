//! Code graph extraction (design D11), run per file inside the file's index transaction.
//!
//! Java: definitions + call / inherit references from the grammar's tags query and import edges; routes and constants
//! come from `routes`. OpenAPI: routes only.
use super::chunk::{Chunk, parser};
use super::routes::{java_routes, node_text, openapi_routes, qual_name};
use crate::config;
use crate::store::{Edge, GraphIn};

type SymbolIn = (String, String, String, i64, i64);
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, Query, QueryCursor};

fn skip(name: &str) -> bool {
    name.chars().count() < config::MIN_SYMBOL
        || config::STOP_NAMES.contains(&name.to_lowercase().as_str())
}

/// Declared type of each variable, parameter and field name in the file (`RefundService svc` -> svc: RefundService), so a
/// call hint `svc.create()` can name the receiver's class.
/// shortcut: one map per file, not per scope: a name declared with two different types (or as `var`) is dropped and its
/// calls keep the variable name as hint; scope it if that proves common.
fn var_types(root: Node, src: &[u8]) -> HashMap<String, String> {
    let mut types: HashMap<String, Option<String>> = HashMap::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let mut cur = n.walk();
        stack.extend(n.named_children(&mut cur));
        let Some(t) = n.child_by_field_name("type") else {
            continue;
        };
        if !matches!(
            n.kind(),
            "field_declaration"
                | "local_variable_declaration"
                | "formal_parameter"
                | "catch_formal_parameter"
                | "enhanced_for_statement"
                | "resource"
        ) {
            continue;
        }
        let text = node_text(t, src);
        let tname = text.split('<').next().unwrap_or("");
        let tname = tname.split('[').next().unwrap_or("");
        let tname = tname.rsplit('.').next().unwrap_or("").trim().to_string();
        let mut names: Vec<Node> = n
            .named_children(&mut cur)
            .filter(|d| d.kind() == "variable_declarator")
            .filter_map(|d| d.child_by_field_name("name"))
            .collect();
        if names.is_empty() {
            names.extend(n.child_by_field_name("name"));
        }
        for nm in names {
            let v = node_text(nm, src);
            let same = match types.get(&v) {
                None => true,
                Some(Some(x)) => *x == tname,
                Some(None) => false,
            };
            types.insert(v, (same && tname != "var").then(|| tname.clone()));
        }
    }
    types
        .into_iter()
        .filter_map(|(k, v)| v.filter(|x| !x.is_empty()).map(|v| (k, v)))
        .collect()
}

fn tag_rows(root: Node, src: &[u8]) -> Result<(Vec<SymbolIn>, Vec<Edge>)> {
    let q = Query::new(
        &tree_sitter_java::LANGUAGE.into(),
        tree_sitter_java::TAGS_QUERY,
    )
    .context("java tags query")?;
    let names = q.capture_names();
    let types = var_types(root, src);
    let (mut symbols, mut edges) = (vec![], vec![]);
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&q, root, src);
    while let Some(m) = matches.next() {
        // first node of each capture name, in match order
        let mut caps: Vec<(&str, Node)> = vec![];
        let mut seen = HashSet::new();
        for c in m.captures() {
            let nm = names[c.index as usize];
            if seen.insert(nm) {
                caps.push((nm, c.node));
            }
        }
        let Some(&(_, name_n)) = caps.iter().find(|(k, _)| *k == "name") else {
            continue;
        };
        let name = node_text(name_n, src);
        let line = name_n.start_position().row as i64 + 1;
        for &(cap, n) in &caps {
            if let Some(kind) = cap.strip_prefix("definition.") {
                if !skip(&name) {
                    symbols.push((
                        name.clone(),
                        qual_name(n, src).unwrap_or_default(),
                        kind.split('.').next().unwrap_or("").to_string(),
                        n.start_position().row as i64 + 1,
                        n.end_position().row as i64 + 1,
                    ));
                }
            } else if skip(&name) {
                continue;
            } else if cap == "reference.call" {
                // name_n is the method; its parent is the invocation. Receiver: `refundService.create()` /
                // `this.refundService.create()` -> refundService
                let mut obj = name_n
                    .parent()
                    .and_then(|p| p.child_by_field_name("object"));
                if let Some(o) = obj.filter(|o| o.kind() == "field_access") {
                    obj = o.child_by_field_name("field");
                }
                let hint = obj
                    .filter(|o| o.kind() == "identifier")
                    .map(|o| node_text(o, src));
                // variable -> its declared class
                let hint = hint.map(|h| {
                    if h.chars().next().is_some_and(char::is_lowercase) {
                        types.get(&h).cloned().unwrap_or(h)
                    } else {
                        h
                    }
                });
                edges.push((
                    "call".into(),
                    qual_name(name_n, src),
                    name.clone(),
                    hint,
                    line,
                ));
            } else if cap == "reference.class" {
                let k = if n.kind() == "superclass" {
                    "inherit"
                } else {
                    "call"
                };
                edges.push((k.into(), qual_name(name_n, src), name.clone(), None, line));
            } else if cap == "reference.implementation" {
                edges.push((
                    "inherit".into(),
                    qual_name(name_n, src),
                    name.clone(),
                    None,
                    line,
                ));
            }
        }
    }
    Ok((symbols, edges))
}

fn imports(root: Node, src: &[u8]) -> Vec<Edge> {
    let mut out = vec![];
    let mut cur = root.walk();
    for c in root.children(&mut cur) {
        if c.kind() != "import_declaration" {
            continue;
        }
        let mut c2 = c.walk();
        // `a.b.*` has an asterisk sibling, not matched
        let sc = c
            .named_children(&mut c2)
            .find(|x| x.kind() == "scoped_identifier");
        let n = c.child_count();
        let star = n >= 2 && c.child(n - 2).is_some_and(|x| x.kind() == "asterisk");
        let Some(sc) = sc.filter(|_| !star) else {
            continue;
        };
        let fqn = node_text(sc, src);
        let name = fqn.rsplit('.').next().unwrap_or("").to_string();
        if !skip(&name) && !fqn.starts_with("java.") && !fqn.starts_with("javax.") {
            out.push((
                "import".into(),
                None,
                name,
                Some(fqn),
                c.start_position().row as i64 + 1,
            ));
        }
    }
    out
}

/// Graph rows of one file (empty for languages without a tags query).
pub fn extract(lang: &str, text: &str, chunks: &[Chunk]) -> Result<GraphIn> {
    if let Some((_, grammar)) = config::TS_LANGS.iter().find(|(l, _)| *l == lang) {
        let tree = parser(grammar)?
            .parse(text, None)
            .context("tree-sitter parse")?;
        let (root, src) = (tree.root_node(), text.as_bytes());
        let (symbols, mut edges) = tag_rows(root, src)?;
        edges.extend(imports(root, src));
        let (routes, consts) = java_routes(root, src);
        return Ok(GraphIn {
            symbols,
            edges,
            routes,
            consts,
        });
    }
    if lang == "yaml" || lang == "json" {
        return Ok(GraphIn {
            routes: openapi_routes(chunks),
            ..GraphIn::default()
        });
    }
    Ok(GraphIn::default())
}
