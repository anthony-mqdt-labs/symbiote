---
name: user-testing
description: Run a collaborative user-testing session of Symbiote. The operator uses the released app while you watch its events live, explain each stage, and collect findings. Use when the operator asks to test, try or walk through the app with you, or for a guided or live-monitored session.
---

# Collaborative user testing

Follow `docs/USER-TESTING.md`. It covers roles, setup, the walkthrough script and how to close out.
Read it fully before starting. Rules that are easy to forget:

- **Use the release build.** Check the zip's sha256 against the GitHub release before the operator
  installs it.
- **Never focus the app window or send it keystrokes.** For screenshots, run
  `scripts/winshot.sh <scratchpad>/x.png`, which works with the window in the background.
- **Ask which project folder the app opened.** Opened from Finder, it's `~/Symbiote`. Then arm a
  Monitor with `python3 -I -u scripts/session-watch.py <dir>` (30 min timeout) and re-arm it on
  each expiry.
- **Tier 1 via spark:** `spark run openai` serves `:8102`. Prove the ChatGPT sign-in works with one
  tiny completion, because the health check can't detect an expired sign-in.
- **Saving does not re-run the probe.** The operator runs it.
- **Logs never contain reply text.** Use a screenshot to judge a reply.
- **Close-out:**
  1. Stop the app, its daemon, spark and the Monitor.
  2. Append findings to `docs/evidence/chunk-0.md`.
  3. Propose a fix round.
