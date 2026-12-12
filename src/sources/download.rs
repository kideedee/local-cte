//! Stream a URL to a file: written under a temporary name, renamed on success, so an interrupted download leaves nothing
//! under the final name. The only network code of the engine (used by `download-models`).
use anyhow::{Context, Result, bail};
use std::fs::{self, File};
use std::io;
use std::path::Path;

pub fn fetch(url: &str, dest: &Path) -> Result<()> {
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    let tmp = dest.with_extension("part");
    let result = (|| -> Result<()> {
        let resp = ureq::get(url)
            .call()
            .with_context(|| format!("GET {url}"))?;
        let want: Option<u64> = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok());
        let mut f = File::create(&tmp).with_context(|| format!("create {}", tmp.display()))?;
        let got = io::copy(&mut resp.into_body().into_reader(), &mut f)
            .with_context(|| format!("download {url}"))?;
        if want.is_some_and(|w| w != got) {
            bail!("download {url}: got {got} bytes of {}", want.unwrap_or(0));
        }
        fs::rename(&tmp, dest).with_context(|| format!("rename to {}", dest.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
