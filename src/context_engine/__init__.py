"""Package context_engine: a local code search engine served to Claude Code over MCP.

Exposes `main()`, the entry point of the `context-engine` console script (pyproject.toml), which runs cli.main."""


def main() -> None:
    from .cli import main as run
    run()
