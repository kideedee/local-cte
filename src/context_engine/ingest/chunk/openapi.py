"""OpenAPI / Swagger chunking (yaml or json with a top-level `openapi` / `swagger` key): one chunk per path + method,
kind `api`, symbol `POST /refunds`, text = method, path, summary, description, parameter names, referenced schema names."""
import logging
import yaml
from ... import config
from .fallback import Chunk

log = logging.getLogger("context_engine")
Loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)


def _refs(o, out: list) -> None:
    if isinstance(o, dict):
        for k, v in o.items():
            if k == "$ref" and isinstance(v, str):
                out.append(v.rsplit("/", 1)[-1])
            else:
                _refs(v, out)
    elif isinstance(o, list):
        for v in o:
            _refs(v, out)


def _last_line(n, lines: list) -> int:
    m = n.end_mark  # block nodes end at the next token: if that starts a line, the node ended above it
    end = m.line if not lines[m.line][:m.column].strip() else m.line + 1
    while end > n.start_mark.line + 1 and (not lines[end - 1].strip() or lines[end - 1].lstrip().startswith("#")):
        end -= 1  # trailing blank / comment lines belong to nobody
    return end


def chunk(rel: str, text: str, lang: str) -> list[Chunk] | None:
    """Chunks, or None for non-OpenAPI files (silently) and unparsable OpenAPI files (with a warning)."""
    if not config.OPENAPI_HINT.search(text):
        return None
    ld = Loader(text.replace("\t", " ") if lang == "json" else text)  # tabs are legal JSON whitespace, not YAML
    try:
        node = ld.get_single_node()
        data = ld.construct_document(node)
    except yaml.YAMLError as e:
        log.warning("openapi parse failed, using line windows: %s (%s)", rel, str(e).splitlines()[0] if str(e) else e)
        return None
    finally:
        ld.dispose()
    if not isinstance(data, dict) or not ({"openapi", "swagger"} & data.keys()) or not isinstance(data.get("paths"), dict):
        return None
    lines = text.split("\n") + [""]
    pnode = next((v for k, v in node.value if k.value == "paths"), None)
    out = []
    for pk, pv in pnode.value:
        for mk, mv in pv.value if isinstance(pv, yaml.MappingNode) else []:
            op = (data["paths"].get(pk.value) or {}).get(mk.value)
            if mk.value.lower() not in config.HTTP_METHODS or not isinstance(op, dict):
                continue
            sym = f"{mk.value.upper()} {pk.value}"
            params = [p.get("name") for p in op.get("parameters") or [] if isinstance(p, dict) and p.get("name")]
            refs: list = []
            _refs(op, refs)
            body = [sym, *(str(op.get(f)) for f in ("operationId", "summary", "description") if op.get(f)),
                    *(["parameters: " + " ".join(params)] if params else []),
                    *(["schemas: " + " ".join(dict.fromkeys(refs))] if refs else [])]
            out.append(Chunk(mk.start_mark.line + 1, _last_line(mv, lines), "api", sym, "\n".join(body)))
    return out or None
