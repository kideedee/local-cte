//! HTTP routes of the code graph (design D11), run per file inside the file's index transaction.
//!
//! Java: JAX-RS server routes (class @Path + verb annotation + method @Path), string constants, and client paths: whole
//! literals, and `+` concatenations stored as templates (literal / name / unknown parts). Paths written with constants are
//! completed later by `resolve`, once the constants of every file are known.
//! OpenAPI: one server route per operation chunk. HTTP edges are not stored: `retrieve::related` joins client and server
//! routes on the normalised path, so they are always current. Also holds the tree helpers shared with `graph`.
use super::chunk::Chunk;
use crate::config;
use crate::store::RouteIn;
use crate::text::route_norm;
use std::collections::{BTreeSet, HashMap};
use tree_sitter::Node;

pub fn node_text(n: Node, src: &[u8]) -> String {
    String::from_utf8_lossy(&src[n.byte_range()]).into_owned()
}

/// Text of a field child (`""` when the grammar leaves it out).
fn field_text(n: Node, field: &str, src: &[u8]) -> String {
    n.child_by_field_name(field)
        .map_or(String::new(), |x| node_text(x, src))
}

/// Qualified name of the declaration enclosing (or being) node n: Outer.Inner.method.
pub fn qual_name(n: Node, src: &[u8]) -> Option<String> {
    let mut names = vec![];
    let mut cur = Some(n);
    while let Some(x) = cur {
        if config::JAVA_DECLS.contains(&x.kind())
            && let Some(nm) = x.child_by_field_name("name")
        {
            names.push(node_text(nm, src));
        }
        cur = x.parent();
    }
    names.reverse();
    let q = names.join(".");
    (!q.is_empty()).then_some(q)
}

/// `[1:-1]` of a string literal's source text (the quotes, also those of a text block, go).
fn unquote(s: &str) -> &str {
    s.get(1..s.len().saturating_sub(1)).unwrap_or("")
}

/// (simple name, argument expression node or None) of every annotation of a declaration.
fn anns<'a>(decl: Node<'a>, src: &[u8]) -> Vec<(String, Option<Node<'a>>)> {
    let mut cur = decl.walk();
    let Some(mods) = decl.children(&mut cur).find(|c| c.kind() == "modifiers") else {
        return vec![];
    };
    let mut out = vec![];
    let mut c1 = mods.walk();
    for a in mods.children(&mut c1) {
        if a.kind() != "annotation" && a.kind() != "marker_annotation" {
            continue;
        }
        let name = field_text(a, "name", src);
        let name = name.rsplit('.').next().unwrap_or("").to_string();
        let mut arg: Option<Node> = None;
        if let Some(args) = a.child_by_field_name("arguments") {
            let mut c2 = args.walk();
            for c in args.named_children(&mut c2) {
                let pair = c.kind() == "element_value_pair";
                arg = if pair && field_text(c, "key", src) == "value" {
                    c.child_by_field_name("value")
                } else {
                    arg.or(if pair { None } else { Some(c) })
                };
            }
        }
        out.push((name, arg));
    }
    out
}

fn is_const(field: Node, src: &[u8]) -> bool {
    let mut cur = field.walk();
    let mods = field.children(&mut cur).find(|c| c.kind() == "modifiers");
    let text = mods.map_or(String::new(), |m| node_text(m, src));
    let words: BTreeSet<&str> = text.split_whitespace().collect();
    field.parent().is_some_and(|p| p.kind() == "interface_body")
        || (words.contains("static") && words.contains("final"))
}

/// HTTP verb of a client call: an `HttpMethod.X` argument, else the verb in the method name (`getMono` -> GET).
fn verb(call: Node, src: &[u8]) -> Option<String> {
    if let Some(args) = call.child_by_field_name("arguments") {
        let mut cur = args.walk();
        for a in args.named_children(&mut cur) {
            if a.kind() == "field_access" && field_text(a, "object", src) == "HttpMethod" {
                let v = field_text(a, "field", src).to_uppercase();
                if config::JAXRS.contains(&v.as_str()) {
                    return Some(v);
                }
            }
        }
    }
    let name = field_text(call, "name", src);
    config::VERB_CALL
        .captures(&name)
        .map(|m| m[1].to_uppercase())
}

/// Start byte of the method / constructor around n, None at class level.
fn scope(n: Node) -> Option<usize> {
    let mut cur = Some(n);
    while let Some(x) = cur {
        if matches!(x.kind(), "class_body" | "interface_body") {
            return None;
        }
        if matches!(x.kind(), "method_declaration" | "constructor_declaration") {
            return Some(x.start_byte());
        }
        cur = x.parent();
    }
    None
}

/// Lookup key of the variable a path initialises: a local is (method, name), a field its name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Var {
    Local(usize, String),
    Field(String),
}

fn decl_name(n: Node, src: &[u8]) -> Option<Var> {
    let mut cur = Some(n);
    while let Some(x) = cur {
        if matches!(
            x.kind(),
            "method_declaration" | "class_body" | "constructor_declaration"
        ) {
            return None;
        }
        if matches!(x.kind(), "variable_declarator" | "field_declaration") {
            let d = if x.kind() == "variable_declarator" {
                Some(x)
            } else {
                let mut c = x.walk();
                x.children(&mut c)
                    .find(|c| c.kind() == "variable_declarator")
            }?;
            let name = field_text(d, "name", src);
            return Some(match scope(d) {
                Some(s) => Var::Local(s, name),
                None => Var::Field(name),
            });
        }
        cur = x.parent();
    }
    None
}

/// What verb-named calls receive: identifier (a field: by name in the whole file; a local: only inside the calling method)
/// and string-literal start byte -> {verbs}, over all descendants of their arguments.
#[derive(Hash, PartialEq, Eq)]
enum Use {
    Name(String),
    Local(Option<usize>, String),
    Byte(usize),
}

fn verb_uses(calls: &[(Node, String)], src: &[u8]) -> HashMap<Use, BTreeSet<String>> {
    let mut uses: HashMap<Use, BTreeSet<String>> = HashMap::new();
    for (call, v) in calls {
        let Some(args) = call.child_by_field_name("arguments") else {
            continue;
        };
        let mut stack: Vec<Node> = {
            let mut c = args.walk();
            args.children(&mut c).collect()
        };
        while let Some(x) = stack.pop() {
            match x.kind() {
                "identifier" => {
                    let t = node_text(x, src);
                    uses.entry(Use::Name(t.clone()))
                        .or_default()
                        .insert(v.clone());
                    uses.entry(Use::Local(scope(*call), t))
                        .or_default()
                        .insert(v.clone());
                }
                "string_literal" | "binary_expression" => {
                    uses.entry(Use::Byte(x.start_byte()))
                        .or_default()
                        .insert(v.clone());
                }
                _ => {}
            }
            let mut c = x.walk();
            stack.extend(x.children(&mut c));
        }
    }
    uses
}

/// Part of a string expression: `lit` text, `name` (`Cls.CONST` or `CONST`) or unknown.
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Lit(String),
    Name(String),
    Unk,
}

/// Template of a string expression, in order.
fn parts(n: Node, src: &[u8]) -> Vec<Part> {
    let child = |f: &str| n.child_by_field_name(f);
    match n.kind() {
        "string_literal" => return vec![Part::Lit(unquote(&node_text(n, src)).to_string())],
        "binary_expression" if field_text(n, "operator", src) == "+" => {
            let side = |f: &str| child(f).map_or(vec![], |x| parts(x, src));
            return [side("left"), side("right")].concat();
        }
        "parenthesized_expression" if n.named_child_count() > 0 => {
            if let Some(x) = n.named_child(0) {
                return parts(x, src);
            }
        }
        "identifier" | "field_access" => return vec![Part::Name(node_text(n, src))],
        "method_invocation"
            if config::PATH_KEEPING_CALLS.contains(&field_text(n, "name", src).as_str()) =>
        {
            // `Uri.X.replace("{id}", id)` is still route X
            if let Some(o) = child("object") {
                return parts(o, src);
            }
        }
        _ => {}
    }
    vec![Part::Unk]
}

/// A client path found in the tree: a whole literal, or a `+` template.
enum Client<'a> {
    Lit(Node<'a>, String),
    Tmpl(Node<'a>, Vec<Part>),
}

#[derive(Default)]
struct Found<'a> {
    routes: Vec<RouteIn>,
    consts: Vec<(String, String)>,
    clients: Vec<Client<'a>>,
    calls: Vec<(Node<'a>, String)>,
}

/// One pass over the tree: routes of classes, constants, client paths and verb-named calls.
fn walk<'a>(n: Node<'a>, src: &[u8], f: &mut Found<'a>) {
    match n.kind() {
        "class_declaration" | "interface_declaration" => {
            let a = anns(n, src);
            let base = a.iter().find(|(k, _)| k == "Path").map(|(_, x)| *x);
            if let Some(body) = n.child_by_field_name("body") {
                let mut cur = body.walk();
                for m in body.children(&mut cur) {
                    if m.kind() != "method_declaration" {
                        continue;
                    }
                    let ann = anns(m, src);
                    let expr = ann.iter().find(|(k, _)| k == "Path").map(|(_, x)| *x);
                    let text = |x: Option<Option<Node>>| {
                        x.flatten().map_or(String::new(), |x| node_text(x, src))
                    };
                    for (v, _) in ann
                        .iter()
                        .filter(|(k, _)| config::JAXRS.contains(&k.as_str()))
                    {
                        f.routes.push(RouteIn {
                            role: "server".into(),
                            method: Some(v.clone()),
                            base: Some(text(base)),
                            expr: Some(text(expr)),
                            path: None,
                            norm: None,
                            symbol: qual_name(m, src),
                            line: m.start_position().row as i64 + 1,
                        });
                    }
                }
            }
        }
        // constant_declaration = field of an interface (always constant)
        k @ ("field_declaration" | "constant_declaration")
            if k == "constant_declaration" || is_const(n, src) =>
        {
            let mut cur = n.walk();
            for d in n
                .children(&mut cur)
                .filter(|c| c.kind() == "variable_declarator")
            {
                if let Some(v) = d.child_by_field_name("value") {
                    f.consts
                        .push((field_text(d, "name", src), node_text(v, src)));
                }
            }
            return; // constants define paths, they do not call them
        }
        "annotation" if field_text(n, "name", src).rsplit('.').next() == Some("Path") => {
            return;
        }
        "binary_expression" if field_text(n, "operator", src) == "+" => {
            let p = parts(n, src);
            if p.iter()
                .any(|x| matches!(x, Part::Lit(v) if v.contains('/')))
                || p.iter()
                    .any(|x| matches!(x, Part::Name(v) if config::CONST_NAME.is_match(v)))
            {
                f.clients.push(Client::Tmpl(n, p));
                return; // its literals are part of the template, not clients of their own
            }
        }
        "string_literal" => {
            let s = unquote(&node_text(n, src)).to_string();
            if !s.starts_with("\"\"") && config::CLIENT_LITERAL.is_match(&s) {
                f.clients.push(Client::Lit(n, s));
            }
            return;
        }
        "method_invocation" => {
            if let Some(v) = verb(n, src) {
                f.calls.push((n, v));
            }
        }
        _ => {}
    }
    let mut cur = n.walk();
    for c in n.children(&mut cur) {
        walk(c, src, f);
    }
}

/// Python's `json.dumps(parts)`: `[["lit", "/x"], ["name", "A.B"], ["unk", null]]`, non-ASCII as `\uXXXX`.
fn py_json(parts: &[Part]) -> String {
    fn s(t: &str) -> String {
        let mut o = String::from("\"");
        for c in t.chars() {
            match c {
                '"' => o += "\\\"",
                '\\' => o += "\\\\",
                '\n' => o += "\\n",
                '\r' => o += "\\r",
                '\t' => o += "\\t",
                '\u{8}' => o += "\\b",
                '\u{c}' => o += "\\f",
                c if (c as u32) < 0x20 || (c as u32) > 0x7e && (c as u32) != 0x7f => {
                    let mut b = [0u16; 2];
                    for u in c.encode_utf16(&mut b) {
                        o += &format!("\\u{u:04x}");
                    }
                }
                c => o.push(c),
            }
        }
        o + "\""
    }
    let items: Vec<String> = parts
        .iter()
        .map(|p| match p {
            Part::Lit(t) => format!("[\"lit\", {}]", s(t)),
            Part::Name(t) => format!("[\"name\", {}]", s(t)),
            Part::Unk => "[\"unk\", null]".to_string(),
        })
        .collect();
    format!("[{}]", items.join(", "))
}

fn has_field_ancestor(n: Node) -> bool {
    let mut cur = n.parent();
    while let Some(x) = cur {
        if x.kind() == "field_declaration" {
            return true;
        }
        cur = x.parent();
    }
    false
}

/// One row per (literal, verb): the verbs of the calls receiving the literal directly or through the variable it
/// initialises (same file); no such call -> one row with unknown method.
fn client_rows(f: &Found, src: &[u8]) -> Vec<RouteIn> {
    let uses = verb_uses(&f.calls, src);
    let mut out = vec![];
    for c in &f.clients {
        let n = match c {
            Client::Lit(n, _) | Client::Tmpl(n, _) => *n,
        };
        let var = decl_name(n, src);
        let sym = qual_name(n, src);
        let sym = match (&sym, &var) {
            (Some(q), Some(Var::Field(v))) if has_field_ancestor(n) => Some(format!("{q}.{v}")),
            _ => sym,
        };
        let by_var = var.as_ref().and_then(|v| {
            uses.get(&match v {
                Var::Field(name) => Use::Name(name.clone()),
                Var::Local(s, name) => Use::Local(Some(*s), name.clone()),
            })
        });
        let verbs: Vec<Option<String>> = match uses.get(&Use::Byte(n.start_byte())).or(by_var) {
            Some(v) => v.iter().cloned().map(Some).collect(),
            None => vec![None],
        };
        for v in verbs {
            let (expr, path, norm) = match c {
                Client::Lit(_, s) => (None, Some(s.clone()), Some(route_norm(s))),
                Client::Tmpl(_, p) => (Some(py_json(p)), None, None),
            };
            out.push(RouteIn {
                role: "client".into(),
                method: v,
                base: None,
                expr,
                path,
                norm,
                symbol: sym.clone(),
                line: n.start_position().row as i64 + 1,
            });
        }
    }
    out
}

/// (routes, consts) of one parsed Java file.
pub fn java_routes(root: Node, src: &[u8]) -> (Vec<RouteIn>, Vec<(String, String)>) {
    let mut f = Found::default();
    walk(root, src, &mut f);
    let clients = client_rows(&f, src);
    let mut routes = std::mem::take(&mut f.routes);
    routes.extend(clients);
    (routes, f.consts)
}

/// Server routes of OpenAPI operation chunks (`METHOD /path`).
pub fn openapi_routes(chunks: &[Chunk]) -> Vec<RouteIn> {
    let mut out = vec![];
    for c in chunks {
        let sym = c.symbol.as_deref().unwrap_or("");
        let (m, path) = sym.split_once(' ').unwrap_or((sym, ""));
        if c.kind == "api" && !path.is_empty() {
            out.push(RouteIn {
                role: "server".into(),
                method: Some(m.to_uppercase()),
                base: None,
                expr: None,
                path: Some(path.to_string()),
                norm: Some(route_norm(path)),
                symbol: c.symbol.clone(),
                line: c.start as i64,
            });
        }
    }
    out
}
