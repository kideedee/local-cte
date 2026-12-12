//! Local embedding model (design D9, R7), shared by ingest (chunks) and retrieve (queries).
//!
//! ONNX Runtime + the model's tokenizer.json; models live in `models_dir()/<name>` and are fetched only by `download`,
//! the one function here that uses the network (CLI `download-models`). Vectors come back L2-normalised f32;
//! `to_int8` is the storage form. All `ort` calls are confined to this file.
use crate::{config, sources};
use anyhow::{Result, anyhow, bail};
use ort::environment::Environment;
use ort::session::{Session, builder::AutoDevicePolicy};
use ort::value::Tensor;
use sha1::{Digest, Sha1};
use std::borrow::Cow;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use tokenizers::{PaddingDirection, PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};

/// What ingest and retrieve need from a model; tests plug in a fake.
pub trait Embed: Send + Sync {
    fn name(&self) -> &str;
    /// One L2-normalised vector per text (queries get the query prefix, documents the doc prefix).
    fn embed(&self, texts: &[String], query: bool) -> Result<Vec<Vec<f32>>>;
}

pub fn spec(name: &str) -> Option<&'static config::ModelSpec> {
    config::MODEL_SPECS.iter().find(|m| m.name == name)
}

/// True when `name` is a known model whose files are all in `dir/<name>`.
pub fn available_in(dir: &Path, name: &str) -> bool {
    spec(name).is_some_and(|s| {
        sources::all_exist(
            [s.graph, s.tokenizer]
                .into_iter()
                .chain(s.files.iter().copied())
                .map(|f| dir.join(name).join(f)),
        )
    })
}

pub fn available(name: &str) -> bool {
    config::models_dir().is_ok_and(|d| available_in(&d, name))
}

/// Vector cache key: sha1(model name @ pinned revision + sha1 of the embed text), so another model or other weights of the
/// same model never reuse cached vectors.
pub fn key(model: &str, chunk_hash: &str) -> String {
    let rev = spec(model).map_or("", |s| s.revision);
    hex::encode(Sha1::digest(
        format!("{model}@{rev}\n{chunk_hash}").as_bytes(),
    ))
}

/// Unit vector -> int8 in [-127, 127] (numpy `rint`: halves to even).
pub fn to_int8(v: &[f32]) -> Vec<i8> {
    v.iter()
        .map(|x| (x * 127.0).round_ties_even().clamp(-127.0, 127.0) as i8)
        .collect()
}

/// Download every file of `name` into `models_dir()/<name>`.
pub fn download(name: &str) -> Result<()> {
    download_from(&config::models_dir()?, name, "https://huggingface.co")
}

/// `download` with the Hugging Face base URL and model dir explicit (tests point it at a local server).
pub fn download_from(dir: &Path, name: &str, base: &str) -> Result<()> {
    let s = spec(name).ok_or_else(|| anyhow!("unknown model: {name}"))?;
    for f in [s.graph, s.tokenizer]
        .into_iter()
        .chain(s.files.iter().copied())
    {
        let dest = dir.join(name).join(f);
        if sources::all_exist([&dest]) {
            continue; // a file only gets its final name once complete
        }
        sources::fetch(
            &format!("{base}/{}/resolve/{}/{f}", s.repo, s.revision),
            &dest,
        )?;
    }
    Ok(())
}

/// ONNX Runtime allows one environment per process (a model switch loads a second session under it).
static ENV: OnceLock<Environment> = OnceLock::new();

fn environment() -> Result<Environment> {
    if let Some(e) = ENV.get() {
        return Ok(e.clone());
    }
    let e = ort::init()
        .with_name("context-engine")
        .with_telemetry(false) // offline runtime
        .build()
        .map_err(|e| anyhow!("onnx runtime: {e}"))?;
    Ok(ENV.get_or_init(|| e).clone())
}

struct Past {
    name: String,
    heads: i64,
    head_dim: i64,
}

pub struct Embedder {
    name: String,
    spec: &'static config::ModelSpec,
    tok: Tokenizer,
    sess: Mutex<Session>,
    token_type: bool,
    position: bool,
    past: Vec<Past>, // decoder exports (Qwen3): one empty KV tensor per input
}

impl Embedder {
    pub fn load(dir: &Path, name: &str, threads: usize) -> Result<Self> {
        let spec = spec(name).ok_or_else(|| anyhow!("unknown model: {name}"))?;
        let d = dir.join(name);
        let mut tok = Tokenizer::from_file(d.join(spec.tokenizer))
            .map_err(|e| anyhow!("tokenizer {name}: {e}"))?;
        tok.with_truncation(Some(TruncationParams {
            max_length: config::EMBED_MAX_TOKENS,
            ..Default::default()
        }))
        .map_err(|e| anyhow!("truncation: {e}"))?;
        let (pad_token, pad_id) = match (tok.token_to_id("<pad>"), tok.token_to_id("<|endoftext|>"))
        {
            (Some(id), _) => ("<pad>", id),
            (None, e) => ("<|endoftext|>", e.unwrap_or(0)),
        };
        tok.with_padding(Some(PaddingParams {
            strategy: PaddingStrategy::BatchLongest,
            direction: PaddingDirection::Right,
            pad_id,
            pad_token: pad_token.into(),
            ..Default::default()
        }));
        let env = environment()?;
        let sess = Session::builder(&env)
            .map_err(|e| anyhow!("onnx session: {e}"))?
            // CPU only, as Python: ort's default auto device policy picks CoreML on macOS, which rejects the empty KV inputs
            .with_auto_device(AutoDevicePolicy::PreferCPU)
            .map_err(|e| anyhow!("onnx device policy: {e}"))?
            .with_intra_threads(threads)
            .map_err(|e| anyhow!("onnx threads: {e}"))?
            .commit_from_file(d.join(spec.graph))
            .map_err(|e| anyhow!("load {name}: {e}"))?;
        let has = |n: &str| sess.inputs().iter().any(|i| i.name() == n);
        let past = sess
            .inputs()
            .iter()
            .filter(|i| i.name().starts_with("past_key_values"))
            .map(|i| {
                let s = i
                    .dtype()
                    .tensor_shape()
                    .filter(|s| s.len() == 4)
                    .ok_or_else(|| anyhow!("{}: not a 4-d tensor", i.name()))?;
                Ok(Past {
                    name: i.name().to_string(),
                    heads: s[1],
                    head_dim: s[3],
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Embedder {
            name: name.into(),
            spec,
            tok,
            token_type: has("token_type_ids"),
            position: has("position_ids"),
            past,
            sess: Mutex::new(sess),
        })
    }

    fn run_batch(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>> {
        let b = texts.len();
        let enc = self
            .tok
            .encode_batch(texts, true)
            .map_err(|e| anyhow!("tokenize: {e}"))?;
        let n = enc.first().map_or(0, |e| e.get_ids().len());
        let ids: Vec<i64> = enc
            .iter()
            .flat_map(|e| e.get_ids().iter().map(|&i| i as i64))
            .collect();
        let mask: Vec<i64> = enc
            .iter()
            .flat_map(|e| e.get_attention_mask().iter().map(|&i| i as i64))
            .collect();
        if ids.len() != b * n || mask.len() != b * n {
            bail!("ragged batch");
        }
        let shape = [b as i64, n as i64];
        let mut feed: Vec<(Cow<str>, ort::session::SessionInputValue)> = vec![
            (
                "input_ids".into(),
                Tensor::from_array((shape, ids.clone()))?.into(),
            ),
            (
                "attention_mask".into(),
                Tensor::from_array((shape, mask.clone()))?.into(),
            ),
        ];
        if self.token_type {
            feed.push((
                "token_type_ids".into(),
                Tensor::from_array((shape, vec![0i64; b * n]))?.into(),
            ));
        }
        if self.position {
            // max(cumsum(mask) - 1, 0)
            let mut pos = Vec::with_capacity(b * n);
            for row in mask.chunks(n.max(1)) {
                let mut c = 0;
                for m in row {
                    c += m;
                    pos.push((c - 1).max(0));
                }
            }
            feed.push((
                "position_ids".into(),
                Tensor::from_array((shape, pos))?.into(),
            ));
        }
        for p in &self.past {
            let t = Tensor::from_array(([b as i64, p.heads, 0, p.head_dim], Vec::<f32>::new()))?;
            feed.push((p.name.clone().into(), t.into()));
        }
        let mut sess = self.sess.lock().expect("session mutex poisoned");
        let out = sess.run(feed)?;
        let (oshape, data) = out[0].try_extract_tensor::<f32>()?;
        let mut vecs: Vec<Vec<f32>> = if oshape.len() == 3 {
            let (dn, d) = (oshape[1] as usize, oshape[2] as usize);
            (0..b)
                .map(|i| {
                    let h = &data[i * dn * d..(i + 1) * dn * d];
                    let m = &mask[i * n..(i + 1) * n];
                    match self.spec.pooling {
                        config::Pooling::Cls => h[..d].to_vec(),
                        config::Pooling::Last => {
                            let last = (m.iter().sum::<i64>() as usize).saturating_sub(1);
                            h[last * d..(last + 1) * d].to_vec()
                        }
                        config::Pooling::Mean => {
                            let cnt = m.iter().sum::<i64>() as f32;
                            let mut v = vec![0f32; d];
                            for (t, &mk) in m.iter().enumerate() {
                                if mk != 0 {
                                    for (x, y) in v.iter_mut().zip(&h[t * d..(t + 1) * d]) {
                                        *x += y;
                                    }
                                }
                            }
                            v.iter().map(|x| x / cnt).collect()
                        }
                    }
                })
                .collect()
        } else {
            let d = oshape[oshape.len() - 1] as usize;
            data.chunks(d).map(<[f32]>::to_vec).collect()
        };
        for v in &mut vecs {
            let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt() + 1e-12;
            v.iter_mut().for_each(|x| *x /= norm);
        }
        Ok(vecs)
    }
}

impl Embed for Embedder {
    fn name(&self) -> &str {
        &self.name
    }

    /// Texts are sorted by length internally to keep padding small.
    fn embed(&self, texts: &[String], query: bool) -> Result<Vec<Vec<f32>>> {
        let pre = if query {
            self.spec.query_prefix
        } else {
            self.spec.doc_prefix
        };
        let mut order: Vec<usize> = (0..texts.len()).collect();
        order.sort_by_key(|&i| texts[i].chars().count());
        let mut out: Vec<Vec<f32>> = vec![vec![]; texts.len()];
        for idx in order.chunks(config::EMBED_BATCH) {
            let batch = idx.iter().map(|&i| format!("{pre}{}", texts[i])).collect();
            for (&i, v) in idx.iter().zip(self.run_batch(batch)?) {
                out[i] = v;
            }
        }
        Ok(out)
    }
}

/// The process-wide model (one in RAM: after a model switch the old one is dropped).
static LOADED: Mutex<Option<(String, Arc<Embedder>)>> = Mutex::new(None);

/// Process-wide Embedder for the configured model, or None when its files are missing.
pub fn get() -> Result<Option<Arc<Embedder>>> {
    let cfg = config::load()?;
    let dir = config::models_dir()?;
    if !available_in(&dir, &cfg.model) {
        return Ok(None);
    }
    let mut l = LOADED.lock().expect("embedder mutex poisoned");
    if l.as_ref().is_none_or(|(n, _)| *n != cfg.model) {
        *l = None;
        let e = Embedder::load(&dir, &cfg.model, cfg.threads)?;
        *l = Some((cfg.model.clone(), Arc::new(e)));
    }
    Ok(l.as_ref().map(|(_, e)| e.clone()))
}
