//! Graph questions (design D11): who calls / is called by a symbol, and who serves / calls an HTTP route.
//!
//! Edges are stored by target *name*, so they are resolved here: among the definitions with that name the best are those
//! whose class matches the receiver hint (`refundService.create` -> RefundService), then same file, then same repo, then
//! other repos. A capitalised hint is a class name (static call `Tuple.from(...)`, or a variable whose declared type ingest
//! found: `List<X> items; items.add(...)` -> List): when no candidate's class matches it, the callee is outside the index
//! and the edge resolves to nothing. A lower-case hint (a variable of unknown type, e.g. `var`) that matches nothing still
//! falls back to file/repo.
//! HTTP edges are a join on the normalised path: server routes of `repo` vs client literals of every repo (a client whose
//! method is unknown matches any method; one with a known method matches only that method, or any when the question names
//! none).
use crate::config;
use crate::store::{self, Connection, SymbolDef};
use crate::text::route_norm;
use anyhow::Result;
use serde_json::{Map, Value, json};
use std::collections::HashSet;

fn owner(qual: &str, kind: &str) -> String {
    if kind != "method" {
        qual.to_string()
    } else {
        qual.rsplit_once('.').map_or("", |x| x.0).to_string()
    }
}

/// The definitions an edge written in (file_id, repo) most likely refers to.
fn best<'a>(
    cands: &'a [SymbolDef],
    file_id: i64,
    repo: &str,
    hint: Option<&str>,
) -> Vec<&'a SymbolDef> {
    let hint = hint.filter(|h| !h.is_empty());
    let tier = |d: &SymbolDef| {
        let o = owner(
            d.qual.as_deref().unwrap_or(""),
            d.kind.as_deref().unwrap_or(""),
        );
        let o = o.rsplit('.').next().unwrap_or("").to_lowercase();
        (
            !hint.is_some_and(|h| o.starts_with(&h.to_lowercase())),
            d.file_id != file_id,
            d.repo != repo,
        )
    };
    let Some(top) = cands.iter().map(tier).min() else {
        return vec![];
    };
    if hint.is_some_and(|h| h.chars().next().is_some_and(char::is_uppercase))
        && cands.iter().all(|d| tier(d).0)
    {
        return vec![];
    }
    cands.iter().filter(|d| tier(d) == top).collect()
}

fn loc(repo: &str, path: &str, line: i64, symbol: Option<&str>) -> Map<String, Value> {
    let Value::Object(m) = json!({"repo": repo, "path": path, "line": line, "symbol": symbol})
    else {
        unreachable!("json! object")
    };
    m
}

fn cut(v: Vec<Map<String, Value>>) -> Value {
    Value::Array(
        v.into_iter()
            .take(config::RELATED_LIMIT)
            .map(Value::Object)
            .collect(),
    )
}

/// Definitions of `name` (`method`, `Class` or `Class.method`) in repo, with callers, callees, subtypes and importers.
pub fn symbol(db: &Connection, repo: &str, name: &str) -> Result<Value> {
    let short = name.rsplit('.').next().unwrap_or(name);
    let same = store::symbols_named(db, &short.to_lowercase())?;
    let dotted = format!(".{name}");
    let defs: Vec<&SymbolDef> = same
        .iter()
        .filter(|d| {
            let q = d.qual.as_deref().unwrap_or("");
            d.repo == repo && d.name == short && (q == name || q.ends_with(&dotted))
        })
        .collect();
    let definitions: Vec<_> = defs
        .iter()
        .map(|d| {
            let mut m = loc(&d.repo, &d.path, d.start_line, d.qual.as_deref());
            m.insert("kind".into(), json!(d.kind));
            m
        })
        .collect();
    let (mut callers, mut inherited, mut imported, mut callees) = (vec![], vec![], vec![], vec![]);
    let (mut seen_callers, mut seen_inh, mut seen_imp) =
        (HashSet::new(), HashSet::new(), HashSet::new());
    for d in &defs {
        for (kind, out, seen) in [
            ("call", &mut callers, &mut seen_callers),
            ("inherit", &mut inherited, &mut seen_inh),
        ] {
            for e in store::edges_to(db, kind, &d.name)? {
                let key = (e.repo.clone(), e.path.clone(), e.src.clone());
                if best(&same, e.file_id, &e.repo, e.hint.as_deref())
                    .iter()
                    .any(|x| x.id == d.id)
                    && seen.insert(key)
                {
                    out.push(loc(&e.repo, &e.path, e.line, e.src.as_deref()));
                }
            }
        }
        if d.kind.as_deref() != Some("method") {
            for e in store::edges_to(db, "import", &d.name)? {
                let fqn = e.hint.as_deref().unwrap_or("");
                if d.path.ends_with(&format!("{}.java", fqn.replace('.', "/")))
                    && seen_imp.insert((e.repo.clone(), e.path.clone()))
                {
                    imported.push(loc(&e.repo, &e.path, e.line, None));
                }
            }
        }
        let mut seen_c = HashSet::new();
        for e in store::edges_from(db, "call", d.file_id, d.qual.as_deref().unwrap_or(""))? {
            let Some(dst) = e.dst.as_deref() else {
                continue;
            };
            let named: Vec<SymbolDef> = store::symbols_named(db, &dst.to_lowercase())?
                .into_iter()
                .filter(|x| x.name == dst)
                .collect();
            for c in best(&named, d.file_id, &d.repo, e.hint.as_deref()) {
                if seen_c.insert(c.id) {
                    callees.push(loc(&c.repo, &c.path, c.start_line, c.qual.as_deref()));
                }
            }
        }
    }
    Ok(json!({
        "found": !defs.is_empty(), "definitions": cut(definitions), "callers": cut(callers), "callees": cut(callees),
        "inherited_by": cut(inherited), "imported_by": cut(imported),
    }))
}

/// Server handlers of `[METHOD] /path` in repo and the client literals (all repos) whose normalised path equals it.
pub fn route(db: &Connection, repo: &str, spec: &str) -> Result<Value> {
    let spec_t = spec.trim();
    let (head, rest) = spec_t.split_once(' ').unwrap_or((spec_t, ""));
    let (method, path) =
        if !rest.is_empty() && config::JAXRS.contains(&head.to_uppercase().as_str()) {
            (Some(head.to_uppercase()), rest)
        } else {
            (None, spec)
        };
    let norm = route_norm(path);
    let with = |r: &store::RouteRow, key: &str| {
        let mut m = loc(&r.repo, &r.path, r.line, r.symbol.as_deref());
        m.insert("method".into(), json!(r.method));
        m.insert(key.into(), json!(r.raw_path));
        m
    };
    let handlers: Vec<_> = store::route_rows(db, "server", &norm, Some(repo))?
        .iter()
        .filter(|r| method.is_none() || r.method == method)
        .map(|r| with(r, "route"))
        .collect();
    let found = !handlers.is_empty();
    let clients: Vec<_> = store::route_rows(db, "client", &norm, None)?
        .iter()
        .filter(|r| method.is_none() || r.method.is_none() || r.method == method)
        .map(|r| with(r, "literal"))
        .collect();
    Ok(json!({"found": found, "route": norm, "handlers": cut(handlers), "clients": cut(clients)}))
}
