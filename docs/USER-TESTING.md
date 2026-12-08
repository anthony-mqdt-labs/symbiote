# Collaborative user testing

The operator uses the **released** app while the agent watches live and coaches. First run:
2026-12-02 (v0.8.0, Tier 1 with gpt-6.2-sol); findings in `docs/evidence/chunk-0.md`.

Goal: find what tests and fake-LLM audits miss — real-model behaviour, real editors, real pacing,
and how the features overlap once they are all on.

## Roles

- **Operator** drives the app: terminal, editor, buttons, questions. Says what they see.
- **Agent** prepares the setup, watches events, explains each screen, and records findings. It never
  focuses the app window or sends keystrokes. Its typing could land in the operator's terminal, which
  happened once during an audit.

## Setup (agent)

1. **Build under test.** Use the latest release zip, not a dev build. Check its sha256 against
   `gh release view vX.Y.Z --json assets` before the operator installs it.
2. **Tier 1 (optional).** `cd ~/Repos/vibes/spark && spark run openai` in the background. It serves
   `http://127.0.0.1:8102/v1`. The local `/health` and `/v1/models` checks can't tell whether the
   ChatGPT sign-in has expired, so send one tiny chat completion to prove it works. 401 means
   `spark login openai`, which only the operator can do.
3. **Config.** Write it only when the operator asks. Otherwise give them the command. Path:
   `~/.config/symbiote/config.toml`. `model` is required, because spark lists its own default first.
   Detect lists `:8102` as "spark (ChatGPT plan)", but its Use button picks spark's first model,
   so set `model` by hand for a specific one.
   ```toml
   [llm]
   selected = "spark"
   [[llm.endpoints]]
   id = "spark"
   url = "http://127.0.0.1:8102/v1"
   model = "gpt-6.2-sol"
   ```
   The daemon reloads it within ~5 s. Look for `config_reloaded`, then `llm_mode_changed tier1_spark`.

## Launch (operator)

- Install: unzip → `/Applications`. Gatekeeper blocks it ("Apple could not verify…") because it is
  ad-hoc signed, not notarized. Check the zip's hash, then use System Settings → Privacy & Security →
  **Open Anyway**, or `xattr -dr com.apple.quarantine /Applications/Symbiote.app`.
- Opened from Finder, the project is `~/Symbiote`. Opened from a terminal, it is whatever folder you
  pass (`…/MacOS/symbiote-app <dir>`). **Ask which one** before arming the watcher.

## Watch (agent)

- Arm a Monitor, re-arming it on each 30-minute expiry:
  `python3 -I -u scripts/session-watch.py <project-dir>`.
  It prints one line per event:
  - `you → <action>`: something the operator clicked.
  - `PROBE exit=N`: a probe run.
  - `stream file_saved`.
  - Assistant requests and replies, cards, stalls, mode changes, and `⚠` warnings.

  It never shows what the operator typed or what the assistant replied.
- The logs deliberately leave out reply text. To judge a reply, take a screenshot with
  `scripts/winshot.sh <scratch>/x.png` and read the image. This works on any Space, and the app
  stays in the background.
- Stay quiet for routine events. Speak when the operator acts, when something unexpected happens,
  or when a step is done.

## Walkthrough script

One stage at a time. For each: what to do, what they should see, and what it shows about the design.

1. **Launch:** the Tier 0 pill, the "No assistant connected" banner, and the track picker.
2. **Connect the model.** The pill switches to Tier 1. Explain that every feature except Focus
   replies works with no model.
3. **Pick a track.** Slice 00 is checked red in a clean worktree, then the kickoff arrives. Check
   that the kickoff doesn't give away the fix.
4. **Read the red.** The operator clicks Run probe (it runs in the drawer's Probe shell), and the error pointer appears.
   **Saving does not re-run the probe.** Saves only feed stall detection.
5. **Ask and `/hint`.** Compare the levels of help: kickoff, then the hint, then any assistant cards.
6. **Edit, save, probe.** Expect a build error or a test error, then green. Static checks run, then
   the green review.
7. **Map, practice, graded drill, Advance.** Check that old cards clear and that the next slice's
   kickoff doesn't give away the fix either.

## Findings and close-out

- **During the session:** keep a numbered list, roughly by severity: the symptom, the evidence
  (a screenshot or an event line), and a fix sketch.
- **At the end:**
  1. Stop the app, its daemon and spark (`pkill -f "spark run openai"`), and stop the Monitor.
  2. Append the session to `docs/evidence/chunk-0.md`.
  3. Turn the findings into a fix round.
  4. Leave the operator's project folder and config alone unless they ask.
