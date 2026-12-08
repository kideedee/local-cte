"""Local files: read text / TOML, stat, and the cross-process index lock (flock on config.LOCK; the OS drops it
when the holder dies, SIGKILL included)."""
import fcntl, os, time, tomllib
from contextlib import contextmanager
from .. import config


def read_text(path: str, max_size: int | None = None) -> str | None:
    """File text, or None for directories/symlinks/missing/too big/binary/unreadable."""
    if path.endswith("/") or os.path.islink(path) or not os.path.isfile(path):
        return None  # nested git repo entries end with '/'; deleted-but-tracked files are missing
    try:
        if max_size is not None and os.path.getsize(path) > max_size:
            return None
        with open(path, "rb") as f:
            data = f.read()
    except OSError:
        return None
    if b"\0" in data[:8192]:
        return None
    return data.decode("utf-8", errors="replace")


def read_toml(path: str) -> dict:
    if not os.path.isfile(path):
        return {}
    with open(path, "rb") as f:
        return tomllib.load(f)


def file_stat(path: str) -> tuple[int, int]:
    st = os.stat(path)
    return st.st_size, st.st_mtime_ns


def file_size(path) -> int:
    try:
        return os.stat(path).st_size
    except FileNotFoundError:
        return 0


@contextmanager
def index_lock(wait: float = 0):
    """Yield True when the lock was acquired (waiting up to `wait` seconds), False otherwise. Released on exit."""
    config.HOME.mkdir(parents=True, exist_ok=True)
    with open(config.LOCK, "a") as f:
        end = time.time() + wait
        got = False
        while True:
            try:
                fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
                got = True
                break
            except BlockingIOError:
                if time.time() >= end:
                    break
                time.sleep(0.2)
        try:
            yield got
        finally:
            if got:
                fcntl.flock(f, fcntl.LOCK_UN)


def all_exist(paths) -> bool:
    return all(os.path.isfile(p) for p in paths)
