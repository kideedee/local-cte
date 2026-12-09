"""Symbol retriever (design D10): identifiers in the query / keywords matched against definition names of the code graph.

Identifier-shaped words of the query (camelCase, snake_case) and every keyword of 4+ letters (not in the stop-list) must
equal a symbol name; keywords also match as a prefix (`refund` -> RefundService). Plain English words of the query are ignored:
they matched classes like `File` or `Service` and pushed the right chunks down. Case-insensitive. Returns the chunks holding the matched definitions."""
import re
from .. import config, store


def hits(db, query: str, keywords, repos, langs, path_glob, kind) -> list[dict]:
    """Up to SYMBOL_CANDIDATES chunks, exact name matches first, same shape as lexical.hits."""
    def words(text, plain):
        return [w.lower() for w in re.findall(r"[A-Za-z][A-Za-z0-9_]*", text) if len(w) >= config.MIN_SYMBOL and w.lower() not in config.STOP_NAMES
                and (plain or re.search(r"[a-z][A-Z]|_", w))]
    kw = [w for k in keywords or [] for w in words(k, True)]
    exact = list(dict.fromkeys(words(query, False) + kw))
    rows = store.symbol_chunks(db, exact, list(dict.fromkeys(kw)), repos, langs, path_glob, kind, config.SYMBOL_CANDIDATES * 3)
    out, seen = [], set()
    for r in rows:
        if r[:4] not in seen:  # a chunk holding several matched symbols counts once
            seen.add(r[:4])
            out.append(dict(zip(("repo", "path", "start_line", "end_line", "symbol", "kind"), r)))
    return out[:config.SYMBOL_CANDIDATES]
