"""Git calls: list a repo's tracked + untracked-not-ignored files, check that a path is a git working tree."""
import os, subprocess


def list_files(root: str) -> list[str]:
    """Tracked + untracked-not-ignored paths. Raises RuntimeError if root is not a git working tree."""
    r = subprocess.run(["git", "-C", root, "ls-files", "-co", "--exclude-standard", "-z"], capture_output=True)
    if r.returncode != 0:
        raise RuntimeError("path not found" if not os.path.isdir(root) else "not a git working tree")
    return sorted(set(r.stdout.decode("utf-8", "replace").split("\0")) - {""})


def is_git_tree(path: str) -> bool:
    r = subprocess.run(["git", "-C", path, "rev-parse", "--is-inside-work-tree"], capture_output=True, text=True)
    return r.returncode == 0 and r.stdout.strip() == "true"
