"""Package sources: raw file, path and git I/O.

The only place (with config.py) that reads files, stats them, runs git or matches globs.
Holds no indexing policy (what to index is decided in ingest/select.py) and imports only config."""
from .git import list_files, is_git_tree
from .files import read_text, read_toml, file_stat, file_size, index_lock, all_exist
from .paths import glob_re, matches, file_meta
