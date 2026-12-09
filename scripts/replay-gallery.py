#!/usr/bin/env python3
"""T2 heavy tier (docs/UX-EPIC-PREP.md, Phase 1): replay recorded journeys into the real app and
capture one screenshot per step. Only run when the operator asks AND says "hands off": the app
takes focus while it runs (~20 s per journey). GPUI stops drawing occluded windows, so a background
window never shows anything past its first frame (tried 2026-12-02: stale and blank captures).

    python3 -I scripts/replay-gallery.py [--smoke] <symbiote-app binary> <out dir> [journey ...]

Either mode fails if the pane's middle or a Focus reply page had to scroll at any step.

--smoke: no screenshots. Replays every step and fails if the app dies (a render panic only shows
when a state is painted; tests and scripts/smoke.sh never paint a task). ~15 s, still takes focus.
App logs go to <out dir>/logs either way.

Stands in for the daemon: listens on <root>/.symbiote/symbiote.sock before the app starts, so the
app connects instead of spawning one (client.rs). Writes <out>/<journey>/NN.png and <out>/manifest.json.
"""
import hashlib, json, os, re, shutil, socket, subprocess, sys, tempfile, threading, time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SETTLE_S = 2.0  # render time after a step's messages; GPUI repaints well within this


def inputs_hash():
    """Hash of everything the gallery depends on; scripts/gallery-stale check recomputes it."""
    h = hashlib.sha256()
    files = sorted((REPO / "fixtures/journeys").glob("*.jsonl")) + sorted((REPO / "crates/app/src").glob("*.rs"))
    for f in files:
        h.update(f.relative_to(REPO).as_posix().encode() + b"\0" + f.read_bytes())
    return h.hexdigest()


def sock_path(root):
    """Mirror of daemon::sock_path: long paths fall back to $TMPDIR/symbiote-<uid>/<key>.sock."""
    p = root / ".symbiote/symbiote.sock"
    if len(str(p).encode()) < 100:
        return p
    key = hashlib.sha256(str(root).encode()).hexdigest()[:16]
    return Path(os.environ.get("TMPDIR", "/tmp")) / f"symbiote-{os.getuid()}" / f"{key}.sock"


def step_titles(journey):
    g = REPO / f"crates/core/tests/golden/{journey}.txt"
    return {int(m[1]): m[2].strip() for m in re.finditer(r"^## step (\d+):?(.*)$", g.read_text(), re.M)} if g.exists() else {}


def replay(app, out, journey, smoke=False):
    lines = (REPO / f"fixtures/journeys/{journey}.jsonl").read_text().splitlines()
    steps = {}
    for raw in lines:
        msg = json.loads(raw)
        steps.setdefault(msg.pop("step"), []).append(msg)
    root = Path(tempfile.mkdtemp(prefix="symbiote-replay-")).resolve()
    (root / ".symbiote").mkdir()
    sock_file = sock_path(root)
    sock_file.parent.mkdir(mode=0o700, exist_ok=True)
    sock = socket.socket(socket.AF_UNIX)
    sock.bind(str(sock_file))
    sock.listen(8)
    ui = []

    def accept():  # the terminal's zsh hook connects too; only the UI says hello role=ui
        while True:
            try:
                c, _ = sock.accept()
            except OSError:
                return
            f = c.makefile("r")
            if '"ui"' in (f.readline() or ""):
                ui.append(c)
            threading.Thread(target=lambda: [None for _ in f], daemon=True).start()

    threading.Thread(target=accept, daemon=True).start()
    out.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, SYMBIOTE_CONFIG=str(root / "none.toml"),
               SYMBIOTE_LOG_DIR=str(out / "logs"), SYMBIOTE_BIN="/usr/bin/false")
    proc = subprocess.Popen([app, str(root)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    shots = []
    try:
        log = open(out / "winshot.log", "a")  # candidate windows per capture, to audit the pick
        deadline = time.time() + 30
        while not ui and time.time() < deadline:
            time.sleep(0.2)
        if not ui:
            sys.exit(f"{journey}: app never connected")
        time.sleep(SETTLE_S)
        (out / journey).mkdir(parents=True, exist_ok=True)
        titles = step_titles(journey)
        for n in sorted(steps):
            for m in steps[n]:
                ui[0].sendall((json.dumps(m).replace("<root>", str(root)) + "\n").encode())
            time.sleep(0.7 if smoke else SETTLE_S)
            if proc.poll() is not None:
                sys.exit(f"{journey}: app exited at step {n} (code {proc.returncode}); panic in {out / 'logs'}")
            if smoke:
                print(f"{journey} step {n:2}: alive")
                continue
            png = out / journey / f"{n:02}.png"
            subprocess.run([REPO / "scripts/winshot.sh", png, str(proc.pid)], check=True, stdout=subprocess.DEVNULL, stderr=log)
            subprocess.run(["sips", "-Z", "1440", png], check=True, stdout=subprocess.DEVNULL)  # halve repo weight
            if not png.exists():
                sys.exit(f"{journey}: no screenshot for step {n}")
            # Every recorded step changes the screen, so a shot identical to the first is a stale
            # frame: GPUI stopped drawing because another window covered this one.
            first = out / journey / f"{min(steps):02}.png"
            if n != min(steps) and png.read_bytes() == first.read_bytes():
                sys.exit(f"{journey}: step {n} looks like step {min(steps)} (window covered? keep it in front)")
            shots.append({"journey": journey, "step": n, "title": titles.get(n, ""), "file": f"{journey}/{n:02}.png"})
            print(f"{journey} step {n:2}: {titles.get(n, '')}")
    finally:
        proc.terminate()
        proc.wait(timeout=10)
        sock.close()
        sock_file.unlink(missing_ok=True)
        shutil.rmtree(root, ignore_errors=True)
    return shots


def main():
    args = [a for a in sys.argv[1:] if a != "--smoke"]
    smoke = len(args) < len(sys.argv) - 1
    if len(args) < 2:
        sys.exit(__doc__)
    app, out = args[0], Path(args[1])
    journeys = args[2:] or ["go_tier0", "go_tier1", "go_tier1_offline"]
    shots = [s for j in journeys for s in replay(app, out, j, smoke)]
    # Phase 3 (docs/UX-ROADMAP-MODES.md): the pane's middle and a Focus reply page never scroll
    # in a recorded journey. The app logs pane_overflow when one starts to (workspace.rs).
    overflows = [line for f in sorted((out / "logs").rglob("*.jsonl")) for line in f.read_text().splitlines() if '"pane_overflow"' in line and '"overflow":true' in line]
    if overflows:
        sys.exit("pane scrolls in a recorded journey:\n" + "\n".join(overflows))
    if smoke:
        print(f"SMOKE OK: {len(journeys)} journeys replayed, app alive after every step")
        return
    commit = subprocess.run(["git", "-C", REPO, "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    (out / "manifest.json").write_text(json.dumps({"commit": commit, "inputs_sha256": inputs_hash(), "shots": shots}, indent=1) + "\n")
    print(f"{len(shots)} screenshots, manifest at {out / 'manifest.json'}")


if __name__ == "__main__":
    main()
