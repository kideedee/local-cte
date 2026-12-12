"""Daemon process: check the port, set up logging, build the HTTP app whose lifespan starts the indexer and embedder threads, run uvicorn."""
import logging, socket, threading
from contextlib import asynccontextmanager
from .. import config
from ..ingest import STATE, poll_forever, embed_forever
from .mcp_app import mcp


def start_indexer() -> None:
    STATE["indexing"] = True  # before either thread starts, so the embedder cannot run ahead of the first index pass
    threading.Thread(target=poll_forever, daemon=True, name="indexer").start()
    threading.Thread(target=embed_forever, daemon=True, name="embedder").start()


def build_app():
    app = mcp.streamable_http_app(json_response=True)  # path /mcp; already enters session_manager.run() in its lifespan
    inner = app.router.lifespan_context

    @asynccontextmanager
    async def lifespan(a):
        start_indexer()
        async with inner(a):
            yield
    app.router.lifespan_context = lifespan
    return app


def serve() -> None:
    import uvicorn
    port = config.load()["port"]
    with socket.socket() as s:
        try:
            s.bind((config.HOST, port))
        except OSError:
            raise SystemExit(f"port {port} in use; set port in config.toml")
    config.HOME.mkdir(parents=True, exist_ok=True)
    logging.basicConfig(level=logging.INFO, handlers=[logging.FileHandler(config.LOG), logging.StreamHandler()],
                        format="%(asctime)s %(levelname)s %(name)s %(message)s")
    uvicorn.run(build_app(), host=config.HOST, port=port, log_config=None)
