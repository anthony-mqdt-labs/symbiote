#!/usr/bin/env python3
"""Check reference/: ids and links between pages, code that compiles, official links that answer.

    scripts/check-reference.py            structure and code (about 10 s; needs go, rustc, tsc, zsh)
    scripts/check-reference.py --links    also ask every docs: URL (needs the network)

A code block's language is its fence tag. A line that starts with `//# ` is compiled but the app
never shows it. Each language is compiled once, with one package or module per block.
"""
import concurrent.futures as cf
import os, re, subprocess, sys, tempfile, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = ROOT / "reference"
MAX_WIDTH = 92
GO_IMPORTS = {"rand": "math/rand/v2", "pprof": "runtime/pprof", "template": "text/template"}


def load():
    pages, blocks, bad = {}, [], []
    for f in sorted(REF.glob("*.md")):
        page, code, tag = None, None, None
        for n, line in enumerate(f.read_text().splitlines(), 1):
            at = f"{f.name}:{n}"
            if line.startswith("```"):
                if code is None:
                    code, tag, start = [], line[3:].strip(), at
                    if tag not in ("go", "rust", "ts", "sh", "text"):
                        bad.append(f"{at}: unknown code tag {tag!r}")
                else:
                    blocks.append((start, tag, code))
                    code = None
                continue
            if code is not None:
                code.append(line)
                if len(line) > MAX_WIDTH and not line.startswith("//#"):
                    bad.append(f"{at}: {len(line)} columns of code, at most {MAX_WIDTH}")
                continue
            if m := re.match(r"## (.+) \{#([a-z0-9-]+)\}$", line):
                page = f"{f.stem}/{m[2]}"
                if page in pages:
                    bad.append(f"{at}: {page} exists twice")
                pages[page] = {"at": at, "see": [], "docs": []}
            elif line.startswith("## "):
                bad.append(f"{at}: a page needs an id")
            elif page and line.startswith("see: "):
                pages[page]["see"] += [s.strip() for s in line[5:].split(",")]
            elif page and line.startswith("docs: "):
                pages[page]["docs"].append(line.rsplit(" ", 1)[1])
            elif line.startswith("|"):
                bad.append(f"{at}: the app draws no tables")
        if code is not None:
            bad.append(f"{f.name}: a code block is never closed")
    for id, p in pages.items():
        bad += [f"{p['at']}: see {s} doesn't exist" for s in p["see"] if s not in pages]
        bad += [f"{p['at']}: not https: {u}" for u in p["docs"] if not u.startswith("https://")]
    lessons = tomllib.loads((REF / "lessons.toml").read_text())
    for lesson, ids in lessons.items():
        bad += [f"lessons.toml: {lesson}: {i} doesn't exist" for i in ids if i not in pages]
    for s in ROOT.glob("tracks/*/slices/*/slice.toml"):
        key = f"{s.parts[-4]}/{s.parts[-2]}"
        if not lessons.get(key):
            bad.append(f"lessons.toml: {key} has no pages")
    for r in tomllib.loads((REF / "errors.toml").read_text())["rule"]:
        if r["page"] not in pages:
            bad.append(f"errors.toml: {r['page']} doesn't exist")
    return pages, blocks, bad


def run(cmd, cwd, names):
    """The tool's complaints, with our file names in place of the generated ones."""
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, env={**os.environ, "GOFLAGS": "-mod=mod", "GOWORK": "off"})
    if r.returncode == 0:
        return []
    out = r.stdout + r.stderr
    for gen, at in names.items():
        out = out.replace(gen, f"[{at}] {gen}")
    return [f"{cmd[0]} failed:\n{out[:6000]}"]


def body(code):
    return [re.sub(r"^//# ?", "", l) for l in code]


def go(blocks, d):
    std = {}
    for p in subprocess.run(["go", "list", "std"], capture_output=True, text=True, check=True).stdout.split():
        if "internal" not in p and "vendor" not in p:
            std.setdefault(p.rsplit("/", 1)[-1], p)
    std |= GO_IMPORTS
    names = {}
    (d / "go.mod").write_text("module example.com/ref\n\ngo 1.27\n")
    for i, (at, code) in enumerate(blocks):
        src = "\n".join(body(code))
        if not re.search(r"^(func|package|import) ", src, re.M):
            src = "func _() {\n" + src + "\n}"
        if not re.search(r"^package ", src, re.M):
            used = sorted({m for m in re.findall(r"(?<![\w.])([a-z][a-z0-9]*)\.[A-Z]", re.sub(r"//.*", "", src)) if m in std})
            src = "package p\n\n" + "".join(f'import "{std[u]}"\n' for u in used) + "\n" + src
        (d / f"s{i:03}").mkdir()
        (d / f"s{i:03}" / "a.go").write_text(src + "\n")
        names[f"s{i:03}/a.go"] = at
    return run(["go", "vet", "./..."], d, names)


def rust(blocks, d):
    names, mods = {}, []
    for i, (at, code) in enumerate(blocks):
        src = "\n".join(body(code))
        if not re.search(r"^(pub )?(async )?fn |^impl |^mod ", src, re.M):
            src = "fn demo() {\n" + src + "\n}"
        (d / f"s{i:03}.rs").write_text(src + "\n")
        names[f"s{i:03}.rs"] = at
        mods.append(f"mod s{i:03};")
    (d / "lib.rs").write_text("#![allow(unused)]\n" + "\n".join(mods) + "\n")
    return run(["rustc", "--edition", "2024", "--test", "--emit=metadata", "lib.rs"], d, names)


def ts(blocks, d):
    names = {}
    for i, (at, code) in enumerate(blocks):
        (d / f"s{i:03}.ts").write_text("\n".join(body(code)) + "\nexport {};\n")
        names[f"s{i:03}.ts"] = at
    files = sorted(names)
    return run(["tsc", "--noEmit", "--strict", "--target", "es2023", "--lib", "es2023,dom,dom.iterable", "--module", "preserve", "--types", "", *files], d, names)


def sh(blocks, d):
    bad = []
    for at, code in blocks:
        r = subprocess.run(["zsh", "-n"], input="\n".join(code) + "\n", capture_output=True, text=True)
        if r.returncode:
            bad.append(f"{at}: {r.stderr.strip()}")
    return bad


def link(url):
    r = subprocess.run(["curl", "-sSL", "-o", "/dev/null", "-m", "25", "-A", "Mozilla/5.0 (link check)", "-w", "%{http_code} %{url_effective}", url], capture_output=True, text=True)
    code = r.stdout[:3]
    return None if code == "200" else f"{code} {url} {r.stderr.strip()}"


def main():
    pages, blocks, bad = load()
    with cf.ThreadPoolExecutor(20) as pool, tempfile.TemporaryDirectory() as tmp:
        jobs = []
        for tag, check in (("go", go), ("rust", rust), ("ts", ts), ("sh", sh)):
            d = Path(tmp).resolve() / tag
            d.mkdir()
            jobs.append(pool.submit(check, [(at, c) for at, t, c in blocks if t == tag], d))
        urls = sorted({u for p in pages.values() for u in p["docs"]}) if "--links" in sys.argv else []
        links = [pool.submit(link, u) for u in urls]
        for j in jobs:
            bad += j.result()
        bad += [e for l in links if (e := l.result())]
    print("\n".join(bad))
    counts = ", ".join(f"{sum(t == tag for _, t, _ in blocks)} {tag}" for tag in ("go", "rust", "ts", "sh", "text"))
    print(f"{len(pages)} pages, code blocks: {counts}; {len(urls)} links asked; {len(bad)} problems")
    if len(pages) < 100 or not blocks:
        sys.exit("that is too few pages: nothing was checked")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
