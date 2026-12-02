#!/usr/bin/env python3
"""Live watch of a Symbiote user-testing session (docs/USER-TESTING.md).

Tails the daemon log and the project's stream, printing one compact line per meaningful event.
Prints event shapes only — never the learner's text, commands or the assistant's replies (PII).

    python3 -I -u scripts/session-watch.py ~/Symbiote      # project folder the app opened
    python3 -I scripts/session-watch.py --selftest
"""
import glob, json, os, sys, time

LOGDIR = os.path.expanduser(os.environ.get("SYMBIOTE_LOG_DIR", "~/Library/Logs/Symbiote")) + "/symbiote-daemon"
NOISE = {"ipc_sent", "ipc_received", "process_start", "client_hello"}
USER_ACTIONS = {"start_track", "run_probe", "quiz_answer", "advance", "show_map", "practice", "operator", "control"}
KEYS = ["llm_mode", "reason", "slice_id", "kind", "flag", "pass", "error_class", "track", "status", "correct"]


def stream_line(e, probe_cmd):
    ev = e.get("event", "")
    if ev == "cmd_end":
        if (e.get("cmd") or "").strip() == probe_cmd:
            return f"PROBE exit={e.get('exit_code')} {e.get('duration_ms')}ms"
        # Quick successful commands (ls, cd) are noise; failures and slow runs are not.
        if e.get("exit_code") == 0 and (e.get("duration_ms") or 0) < 300:
            return None
        return f"terminal cmd exit={e.get('exit_code')} {e.get('duration_ms')}ms"
    return f"stream {ev} {e.get('path', '')}".strip()


def daemon_line(e):
    ev = e.get("event", "")
    if ev == "ipc_received" and e.get("message_type") in USER_ACTIONS:
        return f"you → {e['message_type']}"
    if ev in NOISE:
        return None
    warn = "⚠ " if e.get("level") in ("warn", "error", "critical") else ""
    return (warn + ev + " " + " ".join(f"{k}={e[k]}" for k in KEYS if e.get(k) not in (None, ""))).strip()


def probe_cmd(project):
    try:
        return json.load(open(os.path.join(project, ".symbiote/state.json"))).get("probe_cmd", "")
    except (OSError, ValueError):
        return ""


def watch(project):
    stream = os.path.join(project, ".symbiote/stream.jsonl")
    start, files = time.time(), {}
    while True:
        paths = sorted(glob.glob(os.path.join(LOGDIR, "*.jsonl")))[-1:] + ([stream] if os.path.exists(stream) else [])
        for p in paths:
            if p not in files:
                files[p] = open(p)
                if os.path.getctime(p) < start:
                    files[p].seek(0, 2)  # existed before the watch: only new lines
            for raw in files[p].readlines():
                try:
                    e = json.loads(raw)
                except ValueError:
                    continue
                out = stream_line(e, probe_cmd(project)) if p == stream else daemon_line(e)
                if out:
                    print(time.strftime("%H:%M:%S"), out, flush=True)
        time.sleep(0.5)


def selftest():
    probe = "go test -run TestValidate ./queue/"
    assert stream_line({"event": "cmd_end", "cmd": probe, "exit_code": 1, "duration_ms": 900}, probe) == "PROBE exit=1 900ms"
    assert stream_line({"event": "cmd_end", "cmd": "ls", "exit_code": 0, "duration_ms": 5}, probe) is None
    assert stream_line({"event": "cmd_end", "cmd": "v", "exit_code": 0, "duration_ms": 49000}, probe) == "terminal cmd exit=0 49000ms"
    assert daemon_line({"event": "ipc_received", "message_type": "input"}) is None, "learner text events stay hidden"
    assert daemon_line({"event": "ipc_received", "message_type": "advance"}) == "you → advance"
    assert daemon_line({"event": "llm_mode_changed", "level": "warn", "llm_mode": "tier0_offline"}) == "⚠ llm_mode_changed llm_mode=tier0_offline"
    print("selftest ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--selftest"]:
        selftest()
    elif len(sys.argv) == 2:
        watch(os.path.expanduser(sys.argv[1]))
    else:
        sys.exit(__doc__)
