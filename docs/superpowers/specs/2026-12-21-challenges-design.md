# Challenges: practice and timed tests beside the capstone

Operator decision, 2026-12-21: build the offline library (B) and the assistant's own problems (C).

**Why.** Half of Symbiote is interview preparation. The capstone stays the way in; this gives the
fundamentals and interview problems a place of their own, without getting in the capstone's way.

## Goals
- Offline: problems by topic, a study page per topic, Run (samples), Submit (hidden cases, with
  "too slow" as a verdict), timed test.
- With an assistant: write a new problem on demand, hints, and a graded "defend your solution".
- A finished lesson points quietly at the matching topic.

## Not goals
- Copies of real certification or site questions, points, badges, rankings.
- Problems that need sockets or goroutine timing: stdin/stdout can't express them. A later slice type.

## Must never happen
- A challenge blocks or changes capstone progress. Its record lives in its own folder.
- A problem with a wrong answer key. Nothing is shown until the check below passes.
- The app switches view, types into a shell, or asks "are you sure".

## Approaches
1. **Another track.** Almost no code, but fixed order, visible tests, one language per copy.
2. **A library with its own runner (chosen).** One set of stdin/stdout cases serves every language.
3. **Assistant-written only.** Nothing offline, and unchecked problems are wrong too often (two of
   the inspiration documents' samples were).

2 is the base; 3 sits on top of it and passes the same check.

## How it works
- **Library:** `challenges/<topic>/{topic.toml,study.md}` and `<topic>/<id>/problem.toml` with
  `solution.go`, `brute.go`, `wrong-*.go`. Problems the assistant writes have the same shape under
  `~/Symbiote/challenges/.symbiote/made/`.
- **The check** (`challenge::prove`): the solution gives every expected output, the brute force agrees
  wherever it finishes, and every wrong program fails a hidden case. `symbiote verify-challenges`
  runs it for the library; the daemon runs it, sandboxed, for the assistant's problems.
- **Big inputs** are written as macros (`{ints 100000 0 9 1}`), so a case is one line and needs no
  toolchain to expand.
- **Work folder:** `~/Symbiote/challenges/<id>/main.*`, a session like a track's: own shell, own
  daemon, own history. The pane shows the problem where a lesson would be.
- **Languages:** Go, Rust, TypeScript, Python (standard library only). Bun runs with `--no-install`:
  by default it fetches missing packages from npm.
- **Review:** a first solve is recorded per topic with the existing ladder (`srs.rs`); help used
  makes it come back sooner.
- **Timed test:** an easy and a medium problem from different topics, 45 minutes. No hint, approach,
  failing input or assistant until it ends. Ending early is one click.

## Builder's calls
Four topics and twelve problems to start; 2 s per case (4 s for TypeScript and Python).
