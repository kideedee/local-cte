//! Route paths written with constants (design D11): server `@Path(Cls.ROOT + "/x")` expressions and client `+` templates are
//! evaluated with the string constants of every indexed file (same file > same repo > any repo). Runs after files change,
//! since a constant in one file can change a route in another; in a client template a leading unknown part is the base URL
//! and is dropped, a later one becomes `{}`.
use crate::config;
use crate::store::{self, Connection};
use crate::text::route_norm;
use anyhow::Result;
use std::collections::HashMap;

/// name -> (file id, repo, expr) of every constant with that name, in table order
type Consts = HashMap<String, Vec<(i64, String, String)>>;

/// Value of a Java string-constant expression (literals, `+`, parentheses, constant names); None when unknown.
fn eval(expr: &str, file_id: i64, repo: &str, consts: &Consts, depth: usize) -> Option<String> {
    if !config::ROUTE_TOKEN.replace_all(expr, "").trim().is_empty() || depth > 8 {
        return None;
    }
    let toks: Vec<&str> = config::ROUTE_TOKEN
        .find_iter(expr)
        .map(|m| m.as_str())
        .collect();
    let mut i = 0;
    seq(&toks, &mut i, file_id, repo, consts, depth)
}

fn seq(
    toks: &[&str],
    i: &mut usize,
    fid: i64,
    repo: &str,
    consts: &Consts,
    depth: usize,
) -> Option<String> {
    let mut out = String::new();
    loop {
        let tok = *toks.get(*i)?;
        *i += 1;
        if tok == "(" {
            out += &seq(toks, i, fid, repo, consts, depth)?;
            if toks.get(*i) != Some(&")") {
                return None;
            }
            *i += 1;
        } else if tok.starts_with('"') {
            out += &tok[1..tok.len() - 1].replace("\\\"", "\"");
        } else if tok != "+" && tok != ")" {
            let cands = consts.get(tok.rsplit('.').next().unwrap_or(tok))?;
            let pick = cands
                .iter()
                .find(|c| c.0 == fid)
                .or_else(|| cands.iter().find(|c| c.1 == repo))
                .or_else(|| cands.first())?;
            out += &eval(&pick.2, pick.0, &pick.1, consts, depth + 1)?;
        } else {
            return None;
        }
        if toks.get(*i) == Some(&"+") {
            *i += 1;
            continue;
        }
        return Some(out);
    }
}

/// Path of a client template: constants resolved, leading unknown parts (base URL) dropped, other unknowns -> `{}`;
/// None unless the result looks like a path.
fn template_path(
    parts: &[(String, Option<String>)],
    fid: i64,
    repo: &str,
    consts: &Consts,
) -> Option<String> {
    let mut vals: Vec<Option<String>> = parts
        .iter()
        .map(|(kind, v)| match (kind.as_str(), v) {
            ("lit", Some(v)) => Some(v.clone()),
            ("name", Some(v)) => eval(v, fid, repo, consts, 0),
            _ => None,
        })
        .collect();
    let lead = vals.iter().take_while(|v| v.is_none()).count();
    vals.drain(..lead);
    let path: String = vals
        .into_iter()
        .map(|v| v.unwrap_or_else(|| "{}".into()))
        .collect();
    config::CLIENT_LITERAL.is_match(&path).then_some(path)
}

/// Fill path / norm of server routes written with constants and of client templates (caller commits). Run after files
/// change: a constant in one file (or repo) can change the path of a route in another.
pub fn resolve_routes(db: &Connection) -> Result<()> {
    let mut consts: Consts = HashMap::new();
    for c in store::all_consts(db)? {
        consts.entry(c.name.unwrap_or_default()).or_default().push((
            c.file_id,
            c.repo,
            c.expr.unwrap_or_default(),
        ));
    }
    for r in store::server_route_exprs(db)? {
        let expr = r
            .expr
            .as_deref()
            .filter(|e| !e.is_empty())
            .unwrap_or("\"\"");
        let path = match r.base.as_deref().filter(|b| !b.is_empty()) {
            Some(base) => eval(base, r.file_id, &r.repo, &consts, 0)
                .zip(eval(expr, r.file_id, &r.repo, &consts, 0))
                .map(|(b, e)| format!("{}/{}", b.trim_end_matches('/'), e.trim_start_matches('/'))),
            None => eval(expr, r.file_id, &r.repo, &consts, 0),
        };
        let norm = path.as_deref().map(route_norm);
        if norm != r.norm {
            store::set_route_path(db, r.id, path.as_deref(), norm.as_deref())?;
        }
    }
    for r in store::client_route_templates(db)? {
        let parts: Vec<(String, Option<String>)> =
            serde_json::from_str(r.expr.as_deref().unwrap_or("[]"))?;
        let path = template_path(&parts, r.file_id, &r.repo, &consts);
        let norm = path.as_deref().map(route_norm);
        if norm != r.norm {
            store::set_route_path(db, r.id, path.as_deref(), norm.as_deref())?;
        }
    }
    Ok(())
}
