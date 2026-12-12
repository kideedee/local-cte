//! Text analysis shared by ingest and retrieve, so both sides produce the same tokens.
//!
//! `fold`: strip diacritics (incl. đ) and lowercase. `parts`: split camelCase / snake_case into lowercase words.
//! `idents`: sub-words of every compound identifier in a text, stored in the FTS `idents` column.
//! `drop_vi`: remove words containing Vietnamese letters (comments / strings), so they are neither indexed nor embedded.
//! `route_norm`: normal form of an HTTP path.
use crate::config;
use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

pub fn fold(s: &str) -> String {
    let nfd: String = s.replace('đ', "d").replace('Đ', "D").nfd().collect();
    config::MARK_NONSPACING.replace_all(&nfd, "").to_lowercase()
}

// Python's `\d` is Unicode (Nd) like Rust's; ASCII letters are what `[A-Z]` / `[a-z]` mean there.
fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || (!c.is_ascii() && config::DIGIT.is_match(c.encode_utf8(&mut [0; 4])))
}

/// `getRefundById` -> [get, refund, by, id]; `refund_service` -> [refund, service].
/// Hand-written equivalent of Python's `[A-Z]+(?=[A-Z][a-z])|[A-Z]?[a-z]+|[A-Z]+|\d+` (the regex crate has no lookahead).
pub fn parts(word: &str) -> Vec<String> {
    let c: Vec<char> = word.chars().collect();
    let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        let run = |from: usize, f: fn(&char) -> bool| c[from..].iter().take_while(|x| f(x)).count();
        let upper = run(i, char::is_ascii_uppercase);
        let end = if upper >= 2 && c.get(i + upper).is_some_and(char::is_ascii_lowercase) {
            i + upper - 1 // `HTTPServer`: the last capital starts the next word
        } else if upper == 1 && c.get(i + 1).is_some_and(char::is_ascii_lowercase) {
            i + 1 + run(i + 1, char::is_ascii_lowercase)
        } else if upper > 0 {
            i + upper
        } else if c[i].is_ascii_lowercase() {
            i + run(i, char::is_ascii_lowercase)
        } else if is_digit(c[i]) {
            i + c[i..].iter().take_while(|&&x| is_digit(x)).count()
        } else {
            i += 1; // separator: not part of any word
            continue;
        };
        out.push(c[i..end].iter().collect::<String>().to_lowercase());
        i = end;
    }
    out
}

/// Sub-words of every compound identifier in text, for the FTS `idents` column.
pub fn idents(text: &str) -> String {
    let mut subs = BTreeSet::new();
    for w in config::IDENT_WORD.find_iter(text) {
        let p = parts(w.as_str());
        if p.len() > 1 {
            subs.extend(p);
        }
    }
    subs.into_iter().collect::<Vec<_>>().join(" ")
}

/// `log.error("Lỗi xử lý", e)` -> `log.error(" ", e)`: only the Vietnamese words go, code around them stays.
pub fn drop_vi(text: &str) -> String {
    config::WORD
        .replace_all(text, |m: &regex::Captures| {
            if config::VI_CHAR.is_match(&m[0]) {
                String::new()
            } else {
                m[0].to_string()
            }
        })
        .into_owned()
}

/// Normal form of an HTTP path: scheme/host/query removed, lower-cased, `{id}` `{id:int}` `:id` `<id>` `${id}` `%s`
/// and numeric segments -> `{}`, a leading placeholder without '/' (`${BASE}/x`) is a base URL and dropped, trailing '/' removed.
pub fn route_norm(path: &str) -> String {
    let p = config::ROUTE_HOST.replace(path.trim(), "");
    let p = p.split(['?', '#']).next().unwrap_or("");
    let mut segs: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    if !p.starts_with('/')
        && segs
            .first()
            .is_some_and(|s| config::ROUTE_PARAM.is_match(s))
    {
        segs.remove(0);
    }
    let segs: Vec<String> = segs
        .into_iter()
        .map(|s| {
            if config::ROUTE_PARAM.is_match(s) {
                "{}".into()
            } else {
                s.to_lowercase()
            }
        })
        .collect();
    format!("/{}", segs.join("/"))
}
