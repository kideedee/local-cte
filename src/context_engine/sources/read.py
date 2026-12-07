"""Reading files: text of a file (None if missing, symlink, too big or binary) and parsing a TOML file."""
import os, tomllib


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
