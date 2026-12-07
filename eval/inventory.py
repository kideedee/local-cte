"""Corpus inventory (markdown). Usage: inventory.py CORPUS_ROOT
Each top-level dir = a repo. Counts files/lines per extension; detects frameworks from manifests."""
import sys, os
from collections import Counter
from pathlib import Path

SKIP = {".git", "node_modules", "target", "build", "dist", ".venv", "__pycache__", ".idea", ".gradle"}
MANIFESTS = {"pom.xml", "build.gradle", "build.gradle.kts", "package.json", "go.mod", "requirements.txt", "pyproject.toml"}
# substring in manifest text -> framework (cheap detection; false positives possible on comments)
FRAMEWORKS = {"quarkus": "Quarkus", "spring-boot": "Spring Boot", "springframework": "Spring", "micronaut": "Micronaut",
              "jakarta.ws.rs": "JAX-RS", "javax.ws.rs": "JAX-RS", "vertx": "Vert.x", "express": "Express", "@nestjs": "NestJS",
              "fastify": "Fastify", "next": "Next.js", "react": "React", "vue": "Vue", "@angular": "Angular",
              "gin-gonic": "Gin", "labstack/echo": "Echo", "gofiber": "Fiber", "fastapi": "FastAPI", "django": "Django",
              "flask": "Flask"}

JVM, JS, GO, PY = {"pom.xml", "build.gradle", "build.gradle.kts"}, {"package.json"}, {"go.mod"}, {"requirements.txt", "pyproject.toml"}
APPLIES = {n: JVM for n in ("Quarkus", "Spring Boot", "Spring", "Micronaut", "JAX-RS", "Vert.x")}
APPLIES |= {n: JS for n in ("Express", "NestJS", "Fastify", "Next.js", "React", "Vue", "Angular")}
APPLIES |= {n: GO for n in ("Gin", "Echo", "Fiber")} | {n: PY for n in ("FastAPI", "Django", "Flask")}


def scan(repo):
    ext, manifests = Counter(), []
    lines = Counter()
    for dp, dns, fns in os.walk(repo):
        dns[:] = [d for d in dns if d not in SKIP]
        for fn in fns:
            p = Path(dp, fn)
            e = p.suffix.lower() or fn
            ext[e] += 1
            if fn in MANIFESTS:
                manifests.append(p)
            try:
                if p.stat().st_size < 2_000_000:
                    with open(p, "rb") as f:
                        data = f.read()
                    if b"\0" not in data[:4096]:
                        lines[e] += data.count(b"\n")
            except OSError:
                pass
    fw = {}
    for m in manifests:
        t = m.read_text(errors="ignore").lower()
        for k, name in FRAMEWORKS.items():
            if k in t and m.name in APPLIES[name]:
                fw.setdefault(name, []).append(str(m.relative_to(repo)))
    return ext, lines, manifests, fw


def main(root):
    root = Path(root)
    print(f"# Inventory: {root}\n")
    for repo in sorted(p for p in root.iterdir() if p.is_dir() and p.name not in SKIP):
        ext, lines, manifests, fw = scan(repo)
        print(f"## {repo.name}\n\nFiles: {sum(ext.values())}, text lines: {sum(lines.values())}, manifests: {len(manifests)}\n")
        print("| ext | files | lines |\n|---|---|---|")
        for e, n in ext.most_common(15):
            print(f"| {e} | {n} | {lines[e]} |")
        print("\nFrameworks: " + (", ".join(f"{k} ({len(v)} manifests, e.g. {v[0]})" for k, v in sorted(fw.items())) or "none detected") + "\n")


if __name__ == "__main__":
    main(sys.argv[1])
