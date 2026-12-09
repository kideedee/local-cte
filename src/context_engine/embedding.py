"""Local embedding model (design D9), shared by ingest (chunks) and retrieve (queries).

ONNX Runtime + the model's tokenizer.json; models live in config.MODELS_DIR/<name> and are fetched only by
`download`, the one function here that uses the network (CLI `download-models`). Vectors come back L2-normalised
float32; `to_int8` is the storage form (design D9)."""
import hashlib, threading
import numpy as np
from . import config, sources

_lock = threading.Lock()
_loaded: dict = {}  # model name -> Embedder


def _paths(name: str) -> tuple[str, str]:
    s = config.MODEL_SPECS[name]
    d = config.MODELS_DIR / name
    return str(d / s["graph"]), str(d / s["tokenizer"])


def available(name: str) -> bool:
    """True when `name` is a known model whose files are all downloaded."""
    if name not in config.MODEL_SPECS:
        return False
    s = config.MODEL_SPECS[name]
    return sources.all_exist([config.MODELS_DIR / name / f for f in [s["graph"], s["tokenizer"], *s["files"]]])


def download(name: str) -> None:
    from huggingface_hub import hf_hub_download
    s = config.MODEL_SPECS[name]
    for f in [s["graph"], s["tokenizer"], *s["files"]]:
        hf_hub_download(s["repo"], f, revision=s["revision"], local_dir=config.MODELS_DIR / name)


def key(model: str, chunk_hash: str) -> str:
    """Vector cache key: sha1(model name @ pinned revision + sha1 of the embed text), so another model or other weights of the
    same model never reuse cached vectors."""
    return hashlib.sha1(f"{model}@{config.MODEL_SPECS.get(model, {}).get('revision', '')}\n{chunk_hash}".encode()).hexdigest()


def to_int8(v: np.ndarray) -> np.ndarray:
    """Unit vectors (n, d) float32 -> int8 in [-127, 127]."""
    return np.clip(np.rint(v * 127), -127, 127).astype(np.int8)


class Embedder:
    def __init__(self, name: str, device: str = "cpu"):
        import onnxruntime as ort
        from tokenizers import Tokenizer
        self.name, self.spec = name, config.MODEL_SPECS[name]
        graph, tok = _paths(name)
        self.tok = Tokenizer.from_file(tok)
        self.tok.enable_truncation(config.EMBED_MAX_TOKENS)
        pad = self.tok.token_to_id("<pad>") if self.tok.token_to_id("<pad>") is not None else self.tok.token_to_id("<|endoftext|>") or 0
        self.tok.enable_padding(pad_id=pad, pad_token="<pad>" if self.tok.token_to_id("<pad>") is not None else "<|endoftext|>")
        so = ort.SessionOptions()
        so.intra_op_num_threads = config.load()["threads"]
        providers = (["CUDAExecutionProvider"] if device == "cuda" else []) + ["CPUExecutionProvider"]
        self.sess = ort.InferenceSession(graph, so, providers=providers)
        self.inputs = {i.name for i in self.sess.get_inputs()}
        self.past = [i for i in self.sess.get_inputs() if i.name.startswith("past_key_values")]  # decoder exports (Qwen3)

    def embed(self, texts: list[str], query: bool = False) -> np.ndarray:
        """(n, dim) float32, L2-normalised. Texts are sorted by length internally to keep padding small."""
        pre = self.spec["query_prefix" if query else "doc_prefix"]
        order = sorted(range(len(texts)), key=lambda i: len(texts[i]))
        out = [None] * len(texts)
        for b in range(0, len(order), config.EMBED_BATCH):
            idx = order[b:b + config.EMBED_BATCH]
            enc = self.tok.encode_batch([pre + texts[i] for i in idx])
            ids = np.array([e.ids for e in enc], dtype=np.int64)
            mask = np.array([e.attention_mask for e in enc], dtype=np.int64)
            feed = {"input_ids": ids, "attention_mask": mask}
            if "token_type_ids" in self.inputs:
                feed["token_type_ids"] = np.zeros_like(ids)
            if "position_ids" in self.inputs:
                feed["position_ids"] = np.maximum(np.cumsum(mask, 1) - 1, 0)
            for i in self.past:  # empty KV cache: (batch, heads, 0, head_dim)
                feed[i.name] = np.zeros((len(idx), i.shape[1], 0, i.shape[3]), np.float32)
            h = self.sess.run(None, feed)[0]
            if h.ndim == 3:
                p = self.spec["pooling"]
                if p == "cls":
                    h = h[:, 0]
                elif p == "last":  # right-padded: last real token
                    h = h[np.arange(len(idx)), mask.sum(1) - 1]
                else:
                    m = mask[:, :, None].astype(h.dtype)
                    h = (h * m).sum(1) / m.sum(1)
            h = h.astype(np.float32)
            h /= np.linalg.norm(h, axis=1, keepdims=True) + 1e-12
            for i, v in zip(idx, h):
                out[i] = v
        return np.stack(out) if out else np.zeros((0, 0), np.float32)


def get(name: str | None = None) -> Embedder | None:
    """Process-wide Embedder for the configured model, or None when its files are missing."""
    cfg = config.load()
    name = name or cfg["model"]
    if not available(name):
        return None
    with _lock:
        if name not in _loaded:
            _loaded[name] = Embedder(name, cfg["device"])
        return _loaded[name]


class Reranker:
    """Cross-encoder (design D10): one relevance score per (query, text) pair, higher = more relevant."""
    def __init__(self, name: str, device: str = "cpu"):
        import onnxruntime as ort
        from tokenizers import Tokenizer
        graph, tok = _paths(name)
        self.tok = Tokenizer.from_file(tok)
        self.tok.enable_truncation(config.EMBED_MAX_TOKENS)
        self.tok.enable_padding(pad_id=self.tok.token_to_id("<pad>") or 0, pad_token="<pad>")
        so = ort.SessionOptions()
        so.intra_op_num_threads = config.load()["threads"]
        self.sess = ort.InferenceSession(graph, so, providers=(["CUDAExecutionProvider"] if device == "cuda" else []) + ["CPUExecutionProvider"])
        self.inputs = {i.name for i in self.sess.get_inputs()}

    def score(self, query: str, texts: list[str]) -> list[float]:
        out: list[float] = []
        for b in range(0, len(texts), config.EMBED_BATCH):
            enc = self.tok.encode_batch([(query, t) for t in texts[b:b + config.EMBED_BATCH]])
            feed = {"input_ids": np.array([e.ids for e in enc], dtype=np.int64), "attention_mask": np.array([e.attention_mask for e in enc], dtype=np.int64)}
            out += [float(x) for x in self.sess.run(None, {k: v for k, v in feed.items() if k in self.inputs})[0].reshape(len(enc), -1)[:, 0]]
        return out


def get_reranker() -> Reranker | None:
    """Process-wide Reranker, or None when its files are missing."""
    if not available(config.RERANK_MODEL):
        return None
    with _lock:
        if config.RERANK_MODEL not in _loaded:
            _loaded[config.RERANK_MODEL] = Reranker(config.RERANK_MODEL, config.load()["device"])
        return _loaded[config.RERANK_MODEL]
