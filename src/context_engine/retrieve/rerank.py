"""Optional cross-encoder rerank (design D10): the top RERANK_TOP fused chunks are re-ordered by a reranker score, the rest keep their order."""
import os
from .. import config, embedding, sources


def rerank(chunks: list[dict], query: str, repo_paths: dict, scorer=None) -> list[dict]:
    """chunks: fused, best first. scorer: object with score(query, texts) -> list[float] (default: the ONNX reranker; None available -> unchanged)."""
    scorer = scorer or embedding.get_reranker()
    top = chunks[:config.RERANK_TOP]
    if scorer is None or len(top) < 2:
        return chunks
    texts = []
    for c in top:
        body = sources.read_text(os.path.join(repo_paths.get(c["repo"], ""), c["path"])) or ""
        texts.append(f'{c["path"]} {c["symbol"] or ""}\n' + "\n".join(body.split("\n")[c["start_line"] - 1:c["end_line"]])[:config.RERANK_CHARS])
    s = scorer.score(query, texts)
    order = sorted(range(len(top)), key=lambda i: -s[i])  # stable
    return [{**top[i], "why": [*top[i]["why"], "rerank"]} for i in order] + chunks[config.RERANK_TOP:]
