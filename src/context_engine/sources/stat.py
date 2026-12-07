"""File stat: (size, mtime_ns) of a file, and size of a file that may not exist."""
import os


def file_stat(path: str) -> tuple[int, int]:
    st = os.stat(path)
    return st.st_size, st.st_mtime_ns


def file_size(path) -> int:
    try:
        return os.stat(path).st_size
    except FileNotFoundError:
        return 0
