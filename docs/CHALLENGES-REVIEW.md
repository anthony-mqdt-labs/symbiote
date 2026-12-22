# Challenges: summary and review guide

Built 2026-12-21. Delete this file once the review is done; lasting facts are in
[STATUS.md](../STATUS.md), the [user guide](USER-GUIDE.md#challenges) and the
[design](superpowers/specs/2026-12-21-challenges-design.md).

## What was built

- **Offline:** 4 topics, each with a study page and 3 problems, solved in Go, Rust, TypeScript or
  Python. Run samples, Submit (hidden cases), hint, approach, a 45-minute timed test, review reminders.
- **With an assistant:** it writes new problems, shown only after they pass a check, and **Defend it**
  asks about your solution and grades the answer.
- **Beside the capstone:** own window, own folder (`~/Symbiote/challenges/`), own shell. A finished
  lesson links to its matching topic. Nothing in it touches course progress.

| Part | Where |
| :--- | :--- |
| Problems | `challenges/<topic>/<id>/` |
| Running, judging and proving a problem | `crates/core/src/challenge.rs` |
| Session: open, submit, timed test, assistant | `crates/core/src/daemon/challenges.rs` |
| What the window and pane show / how they are drawn | `crates/app/src/challenge_view.rs` / `challenges.rs` |

**Fixed on the way:** an assistant-written title could put code in your solution file; a leftover
background process could stall judging; links in assistant text could open local files or apps.

**No new dependencies.** Your own solution runs unsandboxed, like anything in your terminal. Programs
the assistant writes to check a problem run in the macOS sandbox.

## What is not proven

- Nobody has seen any of it on screen.
- No real model has written a problem or graded a Defend it answer; tests used canned replies.
- 18 core tests fail on this Mac because they need local TCP connections, which LuLu appears to hold. 14
  failed the same way before this work; the other 4 (`journeys`, `setup_test`) were first run after it.

## Review it (about 20 minutes)

**Open the right app.** `/Applications/Symbiote.app` is still the old build, and both say 0.13.0. Quit
Symbiote, wait a minute so its background process ends, then from the repo:

```sh
open dist/Symbiote.app
```

It is the new build if the header has a **Challenges** link. To install it instead, drag
`dist/Symbiote.app` to Applications and replace the old one. If `dist/` is gone:
`cargo build --release && scripts/bundle-macos.sh`.

### 1. The window
- [ ] **Challenges** in the header, and View ▸ Challenges…, open the window. Esc closes it.
- [ ] Topics and problems are easy to scan; a study page reads well; nothing is cut off.
- [ ] Offline, a topic page says new problems need an assistant.

### 2. Every verdict, without solving anything
Choose **Go**, open **Hash maps & sets ▸ Gift card** and press **Start**. In that window's
terminal, set the repo path once, then copy in one program at a time and press **Submit**:

```sh
P=~/Repos/vibes/crashcourse/symbiote/challenges/hash-maps/gift-card
cp $P/wrong-overwrites.go gift-card/main.go   # Wrong answer
cp $P/brute.go gift-card/main.go              # Too slow
echo oops > gift-card/main.go                 # Doesn't build
cp $P/solution.go gift-card/main.go           # Solved
```

- [ ] The band shows each result, and the failure under it is clear.
- [ ] **Run samples**, **Show hint** and **Show approach** work.
- [ ] Opening the problem again keeps your file. The list marks it ✓.

### 3. Timed test
- [ ] **Timed test** gives two problems and the time left, with no hint or approach buttons.
- [ ] **End test** ends it at once and shows a summary.

### 4. Back to the course
- [ ] **Tracks ▾** returns to your track, exactly where you left it.

### 5. With an assistant connected
- [ ] **Write an easy one** says it is working, then offers **Open** or explains why it failed. It never
      switches your view.
- [ ] The new problem makes sense, and its samples look right to you.
- [ ] On a solved problem, **Defend it** asks about your code and grades the answer.

## To decide
1. Does the look fit, and is the header the right place for the link?
2. Are the 12 problems at the right level? Which topics come next?
3. The version number, and when to push and release.

To undo everything: `git revert -m 1 <the "Merge challenges" commit>`.
Logs: `~/Library/Logs/Symbiote/`.
