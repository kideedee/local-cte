//! OpenAPI / Swagger chunking (yaml or json with a top-level `openapi` / `swagger` key): one chunk per path + method,
//! kind `api`, symbol `POST /refunds`, text = method, path, summary, description, parameter names, referenced schema names.
//!
//! PyYAML's node tree (with start/end marks) is rebuilt from `granit_parser` events (the parser under serde-saphyr).
use super::base::Chunk;
use crate::config;
use serde_saphyr::granit_parser::{Event, Parser, ScalarStyle, StructureStyle};
use std::collections::HashMap;

#[derive(Clone)]
enum Kind {
    Scalar { value: String, plain: bool },
    Map(Vec<(Node, Node)>),
    Seq(Vec<Node>),
}

/// Lines and columns 0-based, like PyYAML's marks.
#[derive(Clone)]
struct Node {
    kind: Kind,
    start_line: usize,
    end: (usize, usize),
}

struct Frame {
    map: bool,
    block: bool,
    anchor: usize,
    start_line: usize,
    items: Vec<Node>,
}

/// A finished node goes into its parent frame (or becomes the root); an anchored one is remembered for aliases.
fn place(
    n: Node,
    anchor: usize,
    stack: &mut [Frame],
    root: &mut Option<Node>,
    anchors: &mut HashMap<usize, Node>,
) {
    if anchor != 0 {
        anchors.insert(anchor, n.clone());
    }
    match stack.last_mut() {
        Some(f) => f.items.push(n),
        None => *root = Some(n),
    }
}

fn compose(text: &str) -> Result<Option<Node>, String> {
    let (mut stack, mut anchors): (Vec<Frame>, HashMap<usize, Node>) = (vec![], HashMap::new());
    let (mut root, mut docs) = (None, 0);
    for ev in Parser::new_from_str(text) {
        let (ev, span) = ev.map_err(|e| e.to_string())?;
        let (start_line, end) = (span.start.line() - 1, (span.end.line() - 1, span.end.col()));
        match ev {
            Event::DocumentStart { .. } => {
                docs += 1;
                if docs > 1 {
                    return Err("expected a single document in the stream".into());
                }
            }
            Event::Scalar {
                value,
                style,
                anchor_id,
                ..
            } => {
                let kind = Kind::Scalar {
                    value: value.into_owned(),
                    plain: matches!(style, ScalarStyle::Plain { .. }),
                };
                place(
                    Node {
                        kind,
                        start_line,
                        end,
                    },
                    anchor_id,
                    &mut stack,
                    &mut root,
                    &mut anchors,
                );
            }
            Event::Alias { anchor_id, .. } => {
                if let Some(n) = anchors.get(&anchor_id).cloned() {
                    place(n, 0, &mut stack, &mut root, &mut anchors);
                }
            }
            Event::MappingStart {
                style, anchor_id, ..
            }
            | Event::SequenceStart {
                style, anchor_id, ..
            } => {
                let map = matches!(ev, Event::MappingStart { .. });
                stack.push(Frame {
                    map,
                    block: matches!(style, StructureStyle::Block),
                    anchor: anchor_id,
                    start_line,
                    items: vec![],
                });
            }
            Event::MappingEnd { .. } | Event::SequenceEnd { .. } => {
                let Some(f) = stack.pop() else { continue };
                // a block node ends where the next token starts, a flow node right after its closing bracket
                let end = if f.block {
                    (span.start.line() - 1, span.start.col())
                } else {
                    end
                };
                let kind = if f.map {
                    let mut it = f.items.into_iter();
                    let mut pairs = vec![];
                    while let (Some(k), Some(v)) = (it.next(), it.next()) {
                        pairs.push((k, v));
                    }
                    Kind::Map(pairs)
                } else {
                    Kind::Seq(f.items)
                };
                place(
                    Node {
                        kind,
                        start_line: f.start_line,
                        end,
                    },
                    f.anchor,
                    &mut stack,
                    &mut root,
                    &mut anchors,
                );
            }
            _ => {}
        }
    }
    Ok(root)
}

impl Node {
    fn get(&self, key: &str) -> Option<&Node> {
        match &self.kind {
            Kind::Map(p) => p
                .iter()
                .rev()
                .find(|(k, _)| k.scalar() == Some(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }
    fn scalar(&self) -> Option<&str> {
        match &self.kind {
            Kind::Scalar { value, .. } => Some(value),
            _ => None,
        }
    }
    fn is_map(&self) -> bool {
        matches!(self.kind, Kind::Map(_))
    }
    /// `str(value)` when Python would find the value truthy, else None. Scalars only.
    /// shortcut: YAML 1.1 null / bool / zero resolution only; a dict or list value (`str()` of a container) is dropped.
    fn text(&self) -> Option<String> {
        let Kind::Scalar { value, plain } = &self.kind else {
            return None;
        };
        if !plain {
            return (!value.is_empty()).then(|| value.clone());
        }
        match value.as_str() {
            "" | "~" | "null" | "Null" | "NULL" | "false" | "False" | "FALSE" | "0" => None,
            "true" | "True" | "TRUE" => Some("True".into()),
            v if v.parse::<f64>().is_ok_and(|f| f == 0.0) => None,
            v => Some(v.into()),
        }
    }
}

fn refs(n: &Node, out: &mut Vec<String>) {
    match &n.kind {
        Kind::Map(pairs) => {
            for (k, v) in pairs {
                match (k.scalar(), v.scalar()) {
                    (Some("$ref"), Some(r)) => {
                        out.push(r.rsplit('/').next().unwrap_or(r).to_string())
                    }
                    _ => refs(v, out),
                }
            }
        }
        Kind::Seq(items) => items.iter().for_each(|v| refs(v, out)),
        Kind::Scalar { .. } => {}
    }
}

/// The 1-based last line of a node: block nodes end at the next token, so when that starts a line the node ended
/// above it; trailing blank / comment lines belong to nobody.
fn last_line(n: &Node, lines: &[&str]) -> usize {
    let (line, col) = n.end;
    let before: String = lines
        .get(line)
        .map_or(String::new(), |l| l.chars().take(col).collect());
    let mut end = if before.trim().is_empty() {
        line
    } else {
        line + 1
    };
    while end > n.start_line + 1
        && lines
            .get(end - 1)
            .is_none_or(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
    {
        end -= 1;
    }
    end
}

/// Chunks, or None for non-OpenAPI files (silently) and unparsable OpenAPI files (with a warning).
pub fn chunk(rel: &str, text: &str, lang: &str) -> Option<Vec<Chunk>> {
    if !config::OPENAPI_HINT.is_match(text) {
        return None;
    }
    let src = if lang == "json" {
        text.replace('\t', " ")
    } else {
        text.to_string()
    }; // tabs are legal JSON whitespace, not YAML
    let root = match compose(&src) {
        Ok(Some(r)) => r,
        Ok(None) => return None,
        Err(e) => {
            log::warn!(
                "openapi parse failed, using line windows: {rel} ({})",
                e.lines().next().unwrap_or(&e)
            );
            return None;
        }
    };
    let paths = root.get("paths").filter(|p| p.is_map())?;
    if root.get("openapi").is_none() && root.get("swagger").is_none() {
        return None;
    }
    let Kind::Map(path_items) = &paths.kind else {
        return None;
    };
    let lines: Vec<&str> = text.split('\n').chain([""]).collect();
    let mut out = vec![];
    for (pk, pv) in path_items {
        let (Some(pname), Kind::Map(methods)) = (pk.scalar(), &pv.kind) else {
            continue;
        };
        for (mk, mv) in methods {
            let Some(mname) = mk.scalar() else { continue };
            let op = paths
                .get(pname)
                .and_then(|p| p.get(mname))
                .filter(|o| o.is_map());
            let Some(op) =
                op.filter(|_| config::HTTP_METHODS.contains(&mname.to_lowercase().as_str()))
            else {
                continue;
            };
            let sym = format!("{} {pname}", mname.to_uppercase());
            let params: Vec<String> = match op.get("parameters").map(|p| &p.kind) {
                Some(Kind::Seq(ps)) => ps
                    .iter()
                    .filter(|p| p.is_map())
                    .filter_map(|p| p.get("name")?.text())
                    .collect(),
                _ => vec![],
            };
            let mut rs = vec![];
            refs(op, &mut rs);
            let mut seen = std::collections::HashSet::new();
            rs.retain(|r| seen.insert(r.clone()));
            let mut body = vec![sym.clone()];
            body.extend(
                ["operationId", "summary", "description"]
                    .iter()
                    .filter_map(|f| op.get(f)?.text()),
            );
            if !params.is_empty() {
                body.push(format!("parameters: {}", params.join(" ")));
            }
            if !rs.is_empty() {
                body.push(format!("schemas: {}", rs.join(" ")));
            }
            out.push(Chunk {
                start: mk.start_line + 1,
                end: last_line(mv, &lines),
                kind: "api".into(),
                symbol: Some(sym),
                text: body.join("\n"),
            });
        }
    }
    (!out.is_empty()).then_some(out)
}
