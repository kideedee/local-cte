//! Code graph tables: `symbols`, `edges`, `routes` (server and client), `consts`; all rows belong to a file and
//! are replaced with it. Name resolution and route matching are done by the callers (retrieve::related, ingest::graph).
use super::marks;
use crate::config;
use anyhow::Result;
use rusqlite::types::Value;
use rusqlite::{Connection, params, params_from_iter};

/// (name, qual, kind, start, end)
pub type SymbolIn = (String, String, String, i64, i64);
/// (kind, src, dst, hint, line)
pub type Edge = (String, Option<String>, String, Option<String>, i64);
/// (name, expr)
pub type ConstIn = (String, String);

/// (role, method, base, expr, path, norm, symbol, line)
pub struct RouteIn {
    pub role: String,
    pub method: Option<String>,
    pub base: Option<String>,
    pub expr: Option<String>,
    pub path: Option<String>, // None until `resolve_routes` completes a route written with constants
    pub norm: Option<String>,
    pub symbol: Option<String>,
    pub line: i64,
}

/// Everything the graph of one file holds.
#[derive(Default)]
pub struct GraphIn {
    pub symbols: Vec<SymbolIn>,
    pub edges: Vec<Edge>,
    pub routes: Vec<RouteIn>,
    pub consts: Vec<ConstIn>,
}

/// Caller commits.
pub fn insert_graph(db: &Connection, file_id: i64, g: &GraphIn) -> Result<()> {
    let mut st = db.prepare("INSERT INTO symbols(file_id,name,lname,qual,kind,start_line,end_line) VALUES(?,?,?,?,?,?,?)")?;
    for (n, q, k, a, b) in &g.symbols {
        st.execute(params![file_id, n, n.to_lowercase(), q, k, a, b])?;
    }
    let mut st = db.prepare("INSERT INTO edges VALUES(?,?,?,?,?,?)")?;
    for (k, s, d, h, l) in &g.edges {
        st.execute(params![file_id, k, s, d, h, l])?;
    }
    let mut st = db.prepare("INSERT INTO routes(file_id,role,method,base,expr,path,norm,symbol,line) VALUES(?,?,?,?,?,?,?,?,?)")?;
    for r in &g.routes {
        st.execute(params![
            file_id, r.role, r.method, r.base, r.expr, r.path, r.norm, r.symbol, r.line
        ])?;
    }
    let mut st = db.prepare("INSERT INTO consts VALUES(?,?,?)")?;
    for (n, e) in &g.consts {
        st.execute(params![file_id, n, e])?;
    }
    Ok(())
}

pub fn delete_graph(db: &Connection, file_id: i64) -> Result<()> {
    for t in config::GRAPH_TABLES {
        db.execute(&format!("DELETE FROM {t} WHERE file_id=?"), [file_id])?;
    }
    Ok(())
}

/// (repo, path, start_line, end_line, symbol, kind)
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolChunk {
    pub repo: String,
    pub path: String,
    pub start_line: i64,
    pub end_line: i64,
    pub symbol: Option<String>,
    pub kind: String,
}

/// Chunks containing a symbol whose lower-cased name is in `exact` or starts with one of `prefixes`; exact matches first, then shorter names.
#[allow(clippy::too_many_arguments)] // mirrors the Python signature
pub fn symbol_chunks(
    db: &Connection,
    exact: &[String],
    prefixes: &[String],
    repos: &[String],
    langs: &[String],
    path_glob: Option<&str>,
    kind: Option<&str>,
    k: usize,
) -> Result<Vec<SymbolChunk>> {
    let mut sql = String::from(
        "SELECT f.repo,f.path,c.start_line,c.end_line,c.symbol,c.kind FROM symbols s JOIN files f ON f.id=s.file_id \
         JOIN chunks c ON c.file_id=f.id AND s.start_line BETWEEN c.start_line AND c.end_line WHERE ",
    );
    let (mut conds, mut args): (Vec<String>, Vec<Value>) = (vec![], vec![]);
    if !exact.is_empty() {
        conds.push(format!("s.lname IN ({})", marks(exact.len())));
        args.extend(exact.iter().map(|e| Value::from(e.clone())));
    }
    for p in prefixes {
        // terms are [a-z0-9_] only (caller), so no LIKE escaping
        conds.push("s.lname LIKE ?".into());
        args.push(format!("{p}%").into());
    }
    if conds.is_empty() {
        return Ok(vec![]);
    }
    sql += &format!("({})", conds.join(" OR "));
    for (col, vals) in [("f.repo", repos), ("f.lang", langs)] {
        if !vals.is_empty() {
            sql += &format!(" AND {col} IN ({})", marks(vals.len()));
            args.extend(vals.iter().map(|v| Value::from(v.clone())));
        }
    }
    if let Some(kind) = kind.filter(|s| !s.is_empty()) {
        sql += " AND c.kind=?";
        args.push(kind.to_string().into());
    }
    if let Some(g) = path_glob.filter(|s| !s.is_empty()) {
        sql += " AND f.path GLOB ?";
        args.push(g.to_string().into());
    }
    let order = if exact.is_empty() {
        String::new()
    } else {
        format!("s.lname IN ({}) DESC,", marks(exact.len()))
    };
    sql += &format!(" ORDER BY {order} length(s.name), f.repo, f.path, s.start_line LIMIT ?");
    args.extend(exact.iter().map(|e| Value::from(e.clone())));
    args.push((k as i64).into());
    let mut st = db.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(args), |r| {
        Ok(SymbolChunk {
            repo: r.get(0)?,
            path: r.get(1)?,
            start_line: r.get(2)?,
            end_line: r.get(3)?,
            symbol: r.get(4)?,
            kind: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (id, file_id, repo, path, name, qual, kind, start_line, end_line)
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolDef {
    pub id: i64,
    pub file_id: i64,
    pub repo: String,
    pub path: String,
    pub name: String,
    pub qual: Option<String>,
    pub kind: Option<String>,
    pub start_line: i64,
    pub end_line: i64,
}

/// Definitions with this lower-cased simple name.
pub fn symbols_named(db: &Connection, lname: &str) -> Result<Vec<SymbolDef>> {
    let mut st = db.prepare(
        "SELECT s.id,s.file_id,f.repo,f.path,s.name,s.qual,s.kind,s.start_line,s.end_line FROM symbols s \
         JOIN files f ON f.id=s.file_id WHERE s.lname=?",
    )?;
    let rows = st.query_map([lname], |r| {
        Ok(SymbolDef {
            id: r.get(0)?,
            file_id: r.get(1)?,
            repo: r.get(2)?,
            path: r.get(3)?,
            name: r.get(4)?,
            qual: r.get(5)?,
            kind: r.get(6)?,
            start_line: r.get(7)?,
            end_line: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (file_id, repo, path, src, hint, line)
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeTo {
    pub file_id: i64,
    pub repo: String,
    pub path: String,
    pub src: Option<String>,
    pub hint: Option<String>,
    pub line: i64,
}

/// Edges of a kind whose target name is `dst`.
pub fn edges_to(db: &Connection, kind: &str, dst: &str) -> Result<Vec<EdgeTo>> {
    let mut st = db.prepare(
        "SELECT e.file_id,f.repo,f.path,e.src,e.hint,e.line FROM edges e JOIN files f ON f.id=e.file_id \
         WHERE e.kind=? AND e.dst=?",
    )?;
    let rows = st.query_map([kind, dst], |r| {
        Ok(EdgeTo {
            file_id: r.get(0)?,
            repo: r.get(1)?,
            path: r.get(2)?,
            src: r.get(3)?,
            hint: r.get(4)?,
            line: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (dst, hint, line)
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeFrom {
    pub dst: Option<String>,
    pub hint: Option<String>,
    pub line: i64,
}

/// Edges of a kind written inside symbol `src` of a file.
pub fn edges_from(db: &Connection, kind: &str, file_id: i64, src: &str) -> Result<Vec<EdgeFrom>> {
    let mut st =
        db.prepare("SELECT dst,hint,line FROM edges WHERE kind=? AND file_id=? AND src=?")?;
    let rows = st.query_map(params![kind, file_id, src], |r| {
        Ok(EdgeFrom {
            dst: r.get(0)?,
            hint: r.get(1)?,
            line: r.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (repo, path, line, symbol, method, raw path)
#[derive(Debug, Clone, PartialEq)]
pub struct RouteRow {
    pub repo: String,
    pub path: String,
    pub line: i64,
    pub symbol: Option<String>,
    pub method: Option<String>,
    pub raw_path: Option<String>,
}

/// Routes of a role with this normalised path.
pub fn route_rows(
    db: &Connection,
    role: &str,
    norm: &str,
    repo: Option<&str>,
) -> Result<Vec<RouteRow>> {
    let mut sql = String::from(
        "SELECT f.repo,f.path,r.line,r.symbol,r.method,r.path FROM routes r JOIN files f ON f.id=r.file_id \
         WHERE r.role=? AND r.norm=?",
    );
    let mut args: Vec<Value> = vec![role.to_string().into(), norm.to_string().into()];
    if let Some(repo) = repo.filter(|s| !s.is_empty()) {
        sql += " AND f.repo=?";
        args.push(repo.to_string().into());
    }
    sql += " ORDER BY f.repo,f.path,r.line";
    let mut st = db.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(args), |r| {
        Ok(RouteRow {
            repo: r.get(0)?,
            path: r.get(1)?,
            line: r.get(2)?,
            symbol: r.get(3)?,
            method: r.get(4)?,
            raw_path: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (id, file_id, repo, base, expr, norm)
#[derive(Debug, Clone, PartialEq)]
pub struct ServerExpr {
    pub id: i64,
    pub file_id: i64,
    pub repo: String,
    pub base: Option<String>,
    pub expr: Option<String>,
    pub norm: Option<String>,
}

/// Server routes written with constant expressions.
pub fn server_route_exprs(db: &Connection) -> Result<Vec<ServerExpr>> {
    let mut st = db.prepare(
        "SELECT r.id,r.file_id,f.repo,r.base,r.expr,r.norm FROM routes r JOIN files f ON f.id=r.file_id \
         WHERE r.role='server' AND r.expr IS NOT NULL",
    )?;
    let rows = st.query_map([], |r| {
        Ok(ServerExpr {
            id: r.get(0)?,
            file_id: r.get(1)?,
            repo: r.get(2)?,
            base: r.get(3)?,
            expr: r.get(4)?,
            norm: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (id, file_id, repo, expr, norm)
#[derive(Debug, Clone, PartialEq)]
pub struct ClientTemplate {
    pub id: i64,
    pub file_id: i64,
    pub repo: String,
    pub expr: Option<String>,
    pub norm: Option<String>,
}

/// Client routes written as `+` templates.
pub fn client_route_templates(db: &Connection) -> Result<Vec<ClientTemplate>> {
    let mut st = db.prepare(
        "SELECT r.id,r.file_id,f.repo,r.expr,r.norm FROM routes r JOIN files f ON f.id=r.file_id \
         WHERE r.role='client' AND r.expr IS NOT NULL",
    )?;
    let rows = st.query_map([], |r| {
        Ok(ClientTemplate {
            id: r.get(0)?,
            file_id: r.get(1)?,
            repo: r.get(2)?,
            expr: r.get(3)?,
            norm: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// (file_id, repo, name, expr)
#[derive(Debug, Clone, PartialEq)]
pub struct ConstRow {
    pub file_id: i64,
    pub repo: String,
    pub name: Option<String>,
    pub expr: Option<String>,
}

/// Every string constant.
pub fn all_consts(db: &Connection) -> Result<Vec<ConstRow>> {
    let mut st = db.prepare(
        "SELECT c.file_id,f.repo,c.name,c.expr FROM consts c JOIN files f ON f.id=c.file_id",
    )?;
    let rows = st.query_map([], |r| {
        Ok(ConstRow {
            file_id: r.get(0)?,
            repo: r.get(1)?,
            name: r.get(2)?,
            expr: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn set_route_path(
    db: &Connection,
    route_id: i64,
    path: Option<&str>,
    norm: Option<&str>,
) -> Result<()> {
    db.execute(
        "UPDATE routes SET path=?, norm=? WHERE id=?",
        params![path, norm, route_id],
    )?;
    Ok(())
}
