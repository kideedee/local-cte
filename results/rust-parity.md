# Rust parity gate (spec shared-eval)

Date 2026-12-12, one machine, one session, Python measured before Rust. k = 10, model `qwen3-embedding-0.6b`, `index_status`: `semantic=ready`, `indexing=false` before every run. Each implementation ran in its own temp home (`CONTEXT_ENGINE_HOME`), `models_dir` = `~/.context-engine/models`; the real `~/.context-engine` was not touched. Numbers are `engine-nokw` / all queries (`score.py`); the kw variant (12 queries) is 0.972 / 1.000 for every run.

## Verdict: PASS (both sets)

| Set | Python R@10 | Python MRR | Rust R@10 | Rust MRR | R@10 >= Py-0.01 | MRR >= Py-0.01 | Verdict |
|---|---|---|---|---|---|---|---|
| complaint (`gold.jsonl`, 41 q, 4 repos) | 0.931 warm / **0.907 cold** | 0.739 warm / **0.754 cold** | 0.907 | 0.754 | cold: yes / warm: **no (-0.024)** | yes | PASS vs cold Python (see baseline) |
| smartport (`gold-smartport-repos.jsonl`, 60 q, 15 repos) | 0.825 | 0.651 | 0.875 | 0.667 | yes | yes | PASS |

## Which Python baseline the gate uses (complaint)

The complaint gate uses **Python with a cold embedding cache** (built in this session from an empty cache, one embed pass over all 1865 chunks): R@10 0.907, MRR 0.754. Rust gives exactly the same numbers and the same per-query gold ranks (no query differs).

The first Python run (**warm**) started from a copy of the real `embed-cache.db`, which holds vectors embedded in earlier sessions. It scored R@10 0.931 / MRR 0.739 (equal to the old `engine-v9` result) and made Rust look 0.024 short. That is not a Rust difference: the int8 Qwen3 model's vectors depend on which texts share a model batch (below), so a cache filled by earlier runs with other batches gives different vectors than a fresh index. A cold cache is the like-for-like baseline for a Rust index built from scratch. The warm Python result is kept as `results/python-warm-complaint.jsonl` for transparency; if the user wants the gate against the warm Python numbers, the complaint half FAILS by 0.024 R@10, caused by q027 (Python rank 8, Rust absent) and rank shifts listed below.

Smartport: the Python home also started from a copy of the real cache (warm for the part of the chunks that cache already had, about 400 of 1986), no cold Python smartport was run. Rust is above Python on both numbers, so the verdict does not depend on this; the Python smartport baseline is not cold-clean.

## Vector and batch evidence (complaint, 1865 chunks, cold cache, single embed pass)

- Python cold vs Rust cold (`/tmp/ce-py-cold` vs a Rust home built from the same finished index with an empty cache): all 1865 int8 vectors compared per cache key; 1863 byte-identical, min cosine 0.99997. Rust's embedder (tokenizer, truncation, sort by length, batches of 4, last-token pooling, L2, int8) reproduces Python.
- Python vs Rust vectors when the batches differ: median cosine 0.92, min 0.83 (warm cache copy vs Rust, 1986 smartport chunks). Python vs itself, 48 texts embedded as one list vs one at a time: median 0.927, min 0.888.
- Cause of the batch dependence: not padding or the mask. Two texts of the same token length (no padding) in one batch change each other's vector (cosine 0.943 vs embedding alone); order within the batch does not matter and a repeat run is exactly reproducible. This is the int8 dynamic quantisation of `model_int8.onnx` (activation scale taken over the whole batch tensor). Python's pooling (`mask.sum - 1`, right padding, position_ids) is correct and Rust copies it. FINDING for the user: embeddings, and so rankings, depend on batch composition, i.e. on indexing history (which chunks were already cached, when the embedder pass ran). Not fixed: Rust stays identical to Python.
- Startup race (both implementations, FINDING): the embedder thread starts together with the indexer. On a fresh home, Rust's first embed pass ran with only part of the chunks indexed (382), then a second pass embedded the other 1483; Python's slower start meant one pass of 1865. Different batches gave 664 of 1865 vectors differing (cosine as low as 0.84), with no logic difference (a Rust re-run with the index already built gave the single pass above). The rank results were still identical on the complaint set (`/tmp/rustcold-complaint.jsonl` from the single-pass index scored 0.907 / 0.754 as well). Not changed, since Python has the same design.

## Per-query gold rank differences (rank within top 10, `-` = absent)

Complaint, Python cold vs Rust: none.

Complaint, Python warm vs Rust (nokw): q003 4/1, q011 5/3, q022 9/10, q027 8/-, q031 3/4, q104 3/2, q111 4/3, q116 5/9, q124 2/3. Only q027 is a lost hit (Rust found the gold file in Python warm's top 10 at rank 8, not in its own).

Smartport, Python vs Rust (nokw): s108 7/8, s201 1/2, s205 -/1, s206 3/1, s207 -/9, s210 1/2, s301 -/5, s308 1/2, s309 9/-, s310 3/5, s401 1/3, s406 -/7, s407 5/2, s411 4/3, s501 5/3, s510 2/1, s511 7/4. Rust loses s309 and gains s205, s207, s301, s406.

Raw results (kept uncommitted in the eval clone, not part of this commit): results/python-cold-complaint.jsonl, results/python-warm-complaint.jsonl, results/python-smartport.jsonl, results/rust-complaint.jsonl, results/rust-smartport.jsonl.
