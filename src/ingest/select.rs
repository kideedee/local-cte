//! File selection policy (design D5): which files of a repo get indexed.
//!
//! git file list, minus built-in excludes and generated files, plus per-repo include/exclude overrides from `.context-engine.toml`.
use crate::{config, sources};
use anyhow::{Result, bail};
use std::path::Path;

pub type Rules = (Vec<String>, Vec<String>);

fn strings(t: &toml::Table, key: &str, file: &str) -> Result<Vec<String>> {
    match t.get(key) {
        None => Ok(vec![]),
        Some(toml::Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(String::from)
                    .ok_or_else(|| anyhow::anyhow!("{file}: `{key}` must be a list of strings"))
            })
            .collect(),
        Some(_) => bail!("{file}: `{key}` must be a list of strings"),
    }
}

/// (include, exclude) globs of the repo's `.context-engine.toml`.
pub fn overrides(root: &str) -> Result<Rules> {
    let file = Path::new(root)
        .join(".context-engine.toml")
        .to_string_lossy()
        .into_owned();
    let t = sources::read_toml(&file)?;
    Ok((
        strings(&t, "include", &file)?,
        strings(&t, "exclude", &file)?,
    ))
}

fn globs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// File text, or None when D5 says skip. Documents (`config::DOC_EXT`) are never indexed: code only.
pub fn read_if_indexable(
    root: &str,
    rel: &str,
    include: &[String],
    exclude: &[String],
) -> Option<String> {
    let lower = rel.to_lowercase();
    if config::DOC_EXT.iter().any(|e| lower.ends_with(e)) {
        return None;
    }
    let text = sources::read_text(
        &Path::new(root).join(rel).to_string_lossy(),
        Some(config::MAX_SIZE),
    )?;
    let inc = sources::matches(rel, &globs(include));
    if sources::matches(rel, &globs(exclude))
        || (!inc && sources::matches(rel, config::BUILTIN_EXCLUDE))
    {
        return None;
    }
    let head = text.splitn(6, '\n').take(5).collect::<Vec<_>>().join("\n");
    if !inc && config::GENERATED.is_match(&head) {
        return None;
    }
    Some(text)
}
