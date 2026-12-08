"""`vectors` table of embed-cache.db: int8 vectors keyed by sha1(model_id + chunk hash), with last_used for pruning."""
import time
from .. import config


def cached_keys(cache) -> set:
    return {r[0] for r in cache.execute("SELECT hash FROM vectors")}


def get_vectors(cache, keys) -> dict:
    """key -> int8 blob for the keys that exist."""
    keys, out = list(keys), {}
    for i in range(0, len(keys), config.KEY_BATCH):
        part = keys[i:i + config.KEY_BATCH]
        out.update(cache.execute(f"SELECT hash,vec FROM vectors WHERE hash IN ({','.join('?' * len(part))})", part).fetchall())
    return out


def put_vectors(cache, rows) -> None:
    """rows: (key, blob) pairs; existing keys are kept (caller commits)."""
    day = time.strftime("%Y-%m-%d")
    cache.executemany("INSERT OR IGNORE INTO vectors(hash,vec,last_used) VALUES(?,?,?)", [(k, v, day) for k, v in rows])


def touch_vectors(cache, keys) -> None:
    day = time.strftime("%Y-%m-%d")
    cache.executemany("UPDATE vectors SET last_used=? WHERE hash=? AND last_used<?", [(day, k, day) for k in keys])


def prune_vectors(cache, days: int) -> int:
    """Delete vectors unused for more than `days` days; returns how many."""
    cut = time.strftime("%Y-%m-%d", time.localtime(time.time() - days * 86400))
    return cache.execute("DELETE FROM vectors WHERE last_used<?", (cut,)).rowcount


def vector_count(cache) -> int:
    return cache.execute("SELECT count(*) FROM vectors").fetchone()[0]
