//! Repo-relative paths: glob matching (pattern -> regex, path vs pattern list) and path-based file metadata
//! (language from extension, kind code / api).
use crate::config;
use regex::Regex;
use std::collections::HashMap;
use std::sync::Mutex;

/// Glob -> regex. No '/' in pattern: match basename at any depth; else anchored at repo root.
pub fn glob_re(pat: &str) -> Regex {
    let mut out = String::from(if pat.contains('/') { "^" } else { "^(?:.*/)?" });
    let mut rest = pat;
    while let Some(c) = rest.chars().next() {
        if let Some(r) = rest.strip_prefix("**/") {
            out += "(?:.*/)?";
            rest = r;
        } else if let Some(r) = rest.strip_prefix("**") {
            out += ".*";
            rest = r;
        } else {
            out += match c {
                '*' => "[^/]*".into(),
                '?' => "[^/]".into(),
                _ => regex::escape(&c.to_string()),
            }
            .as_str();
            rest = &rest[c.len_utf8()..];
        }
    }
    Regex::new(&(out + "$")).expect("escaped glob is a valid regex")
}

/// Is `rel` matched by any of the globs? Compiled globs are kept (Python's `re` caches them too): a sync pass asks
/// about the same ~30 patterns for every file.
pub fn matches(rel: &str, pats: &[&str]) -> bool {
    #[allow(non_upper_case_globals)] // not a constant: a cache, so it stays out of config.rs
    static compiled: Mutex<Option<HashMap<String, Regex>>> = Mutex::new(None);
    let mut guard = compiled.lock().expect("glob cache mutex poisoned");
    let cache = guard.get_or_insert_with(HashMap::new);
    pats.iter().any(|p| {
        cache
            .entry(p.to_string())
            .or_insert_with(|| glob_re(p))
            .is_match(rel)
    })
}

/// Python's `fnmatch.fnmatchcase(name, pat)`: `*` crosses '/', `[...]` classes. Port of `fnmatch.translate`.
pub fn fnmatchcase(name: &str, pat: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let (mut res, mut i) = (String::new(), 0);
    while i < p.len() {
        let c = p[i];
        i += 1;
        match c {
            '*' => {
                res += ".*";
                while p.get(i) == Some(&'*') {
                    i += 1;
                }
            }
            '?' => res += ".",
            '[' => {
                let mut j = i;
                if p.get(j) == Some(&'!') {
                    j += 1;
                }
                if p.get(j) == Some(&']') {
                    j += 1;
                }
                while j < p.len() && p[j] != ']' {
                    j += 1;
                }
                if j >= p.len() {
                    res += "\\[";
                    continue;
                }
                let mut stuff = class_body(&p, i, j);
                i = j + 1;
                if stuff.is_empty() {
                    res += "[^\\s\\S]"; // empty range: never matches
                } else if stuff == "!" {
                    res += "."; // negated empty range: any character
                } else {
                    stuff = stuff
                        .chars()
                        .flat_map(|c| ["&~|[".contains(c).then_some('\\'), Some(c)])
                        .flatten()
                        .collect(); // set operators; `[` would open a nested class
                    if let Some(r) = stuff.strip_prefix('!') {
                        stuff = format!("^{r}");
                    } else if stuff.starts_with('^') {
                        stuff.insert(0, '\\');
                    }
                    res += &format!("[{stuff}]");
                }
            }
            _ => res += &regex::escape(&c.to_string()),
        }
    }
    Regex::new(&format!(r"\A(?s:{res})\z")).is_ok_and(|r| r.is_match(name))
}

/// Body of `[...]` between `from` and `to` as a regex class body (backslashes and range hyphens handled like CPython).
fn class_body(p: &[char], from: usize, to: usize) -> String {
    let esc = |s: &str, hyphen: bool| {
        let s = s.replace('\\', "\\\\");
        if hyphen { s.replace('-', "\\-") } else { s }
    };
    let text = |a: usize, b: usize| p[a..b].iter().collect::<String>();
    if !p[from..to].contains(&'-') {
        return esc(&text(from, to), false);
    }
    let (mut chunks, mut i) = (Vec::<Vec<char>>::new(), from);
    let mut k = if p[i] == '!' { i + 2 } else { i + 1 };
    while let Some(d) = (k..to).find(|&x| p[x] == '-') {
        chunks.push(p[i..d].to_vec());
        i = d + 1;
        k = d + 3;
    }
    if i < to {
        chunks.push(p[i..to].to_vec());
    } else if let Some(last) = chunks.last_mut() {
        last.push('-');
    }
    for k in (1..chunks.len()).rev() {
        // remove empty ranges: invalid in a regex
        if chunks[k - 1].last() > chunks[k].first() {
            let tail = chunks.remove(k);
            let prev = &mut chunks[k - 1];
            prev.pop();
            prev.extend(&tail[1..]);
        }
    }
    chunks
        .iter()
        .map(|c| esc(&c.iter().collect::<String>(), true))
        .collect::<Vec<_>>()
        .join("-")
}

/// (language, kind): language from the extension, kind `api` for openapi/swagger yaml/json, else `code`.
pub fn file_meta(rel: &str) -> (String, &'static str) {
    let base = rel.rsplit('/').next().unwrap_or("");
    // os.path.splitext: the extension starts at the last dot, unless only dots precede it in the basename
    let ext = match base.rfind('.') {
        Some(d) if base[..d].chars().any(|c| c != '.') => base[d..].to_lowercase(),
        _ => String::new(),
    };
    let kind = if [".yaml", ".yml", ".json"].contains(&ext.as_str())
        && base.to_lowercase().starts_with("openapi")
        || base.to_lowercase().starts_with("swagger")
    {
        "api"
    } else {
        "code"
    };
    let lang = match config::LANGS.iter().find(|(e, _)| *e == ext) {
        Some((_, l)) => l.to_string(),
        None if ext.trim_start_matches('.').is_empty() => "text".into(),
        None => ext.trim_start_matches('.').into(),
    };
    (lang, kind)
}
