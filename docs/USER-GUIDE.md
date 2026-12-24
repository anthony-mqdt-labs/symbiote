# Symbiote User Guide (macOS, Apple Silicon)

This guide is for using the downloaded app, not building it from source.

## Install

1. Unzip `Symbiote-<version>-macos-arm64.zip`.
2. Move `Symbiote.app` to `/Applications`.

The bundle is ad-hoc signed and **not notarized**. On macOS 15 Sequoia and later the first launch
is blocked. Use System Settings → Privacy & Security → **Open Anyway**, or clear the quarantine
attribute from a terminal:

```sh
xattr -dr com.apple.quarantine /Applications/Symbiote.app
```

Control-click → Open no longer works on Sequoia.

## Prerequisites

- macOS 13 or later on Apple Silicon.
- The toolchain for the track you pick must be on your `PATH`: Go (1.22+) for the Go track
  (1.26+ for Go MCP, which also downloads the MCP SDK the first time, in lesson 05),
  Rust via rustup for the Rust track, or Bun plus the TypeScript compiler (`tsc`, e.g.
  `bun add -g typescript`) for the TypeScript track.
- `git` (install the Xcode Command Line Tools with `xcode-select --install`).
- Optional: a local LLM server (Ollama or LM Studio) for Tier 1.

## First run

Launch it with the project directory you want to work in:

```sh
/Applications/Symbiote.app/Contents/MacOS/symbiote-app ~/code/my-project
```

Opening the app from Finder or the Dock (no directory given) uses `~/Symbiote`. That folder holds
one project folder per track: `~/Symbiote/go/`, `~/Symbiote/go-mcp/`, `~/Symbiote/rust/`, `~/Symbiote/ts/` (a course
you describe yourself gets a folder named after your description). Symbiote writes its
`.symbiote/` control folder and the slice files into the track's folder; it does not touch your
dotfiles. Pick a track when asked — Go is recommended.

### Switching tracks

Open **View ▸ Choose Track…**, or click the track's name beside
"Symbiote" at the top of the pane. Every track is listed; the one you are on says **Current**, and
each track you have started shows how far you got ("Slice 3 of 10"). Click another track to
switch to it. Nothing is asked and nothing is deleted:

- Each track keeps its own folder, progress and files. Switching back resumes where you left off.
- Each track has its own terminal. The first time you open a track, a new shell starts in its
  folder. The shell you leave keeps running out of sight (a server or editor in it keeps going),
  and switching back shows it exactly as you left it. Symbiote never types `cd` into your shell.
- Symbiote reopens the track you had open last.

### Your own courses

**View ▸ Courses…** (or "New or custom course: Courses…" at the bottom of Choose Track) manages
courses the assistant builds for you. Type what you want to build in **New course** and press
Enter: Symbiote makes a fresh folder for it (`~/Symbiote/<your-words>/`, never reusing one) and
opens it, and the assistant generates the course there. This needs a connected assistant.

The assistant writes the tests in these courses, so Symbiote runs them in a sandbox: no network,
no access to your other files, and no changes to your project beyond build output. **Run probe**
uses the sandbox and shows the result on the band, not in the Probe tab. A test command you type
in your own terminal runs normally, with your full permissions. Lessons can only use packages you
already have installed. The tracks that come with Symbiote run without the sandbox.

Each course has **Open**, **Rename** (Enter saves), **Show in Finder**, **Start over** (archives
this attempt and starts the same description in a new folder) and **Archive**. Archive hides a
course from Choose Track; its folder and files stay where they are, and **Restore** under
"Archived" brings it back. Nothing is ever deleted.

**Upgrading from a version without switching:** if `~/Symbiote` already holds a track's files,
Symbiote moves them once into `~/Symbiote/<track>/` the next time it opens (renames only; nothing
is overwritten). If an editor had those files open, reopen them from the new folder. If the move
can't happen yet (another Symbiote window still uses the folder, or a `~/Symbiote/<track>` folder
of yours is already there), your track keeps working where it is. Choose Track then explains that
switching is off; quit and reopen Symbiote to retry.

## Tier 0 vs Tier 1

Without an LLM, Symbiote runs **Tier 0**: deterministic drills, lessons, probes, and static checks,
with the terminal and Workspace UI fully usable. **Tier 1** adds the assistant, JIT slice
compilation, and role-shifting. It activates once an endpoint is configured and passes its check.

## Connect an LLM

Open Settings (⌘, or the gear in the workspace header), then **Assistant**. The **LLMs** list shows every endpoint in your
config: id, url, pinned model (or "auto"), and the key's env var name with set/unset (never the
key). The selected one is marked ● with its live status — "in use · Tier 1 · <model>", or
"selected · Tier 0 — <reason>" when it can't be reached. With nothing selected, "legacy env /
default" is in use. Click **Use** on any other row to switch to it: Symbiote writes
`llm.selected` in your config.toml (keeping its pinned model, key name and your comments), and
the list updates within a few seconds. `llm.selected` can only be changed this way or by editing
the file — never over `symbiote control`.

No endpoint yet? Click **Detect local servers**. Each preset (spark, spark's ChatGPT-plan proxy on `:8102`, Ollama, LM Studio) shows
reachable/not running; click Use on a reachable one. Symbiote adds it to your config.toml,
selects it, and switches to Tier 1 within a few seconds. A model you pinned with `model = ...` is
kept.

Any OpenAI-compatible endpoint also works by hand. Edit `~/.config/symbiote/config.toml` (create it
if absent), or use **Create config file** in Settings ▸ General:

```toml
version = 1

[llm]
selected = "ollama"
endpoints = [
  { id = "ollama", url = "http://127.0.0.1:11434/v1" },
  { id = "lmstudio", url = "http://127.0.0.1:1234/v1" },
  { id = "spark", url = "http://127.0.0.1:8095/v1" },
]
```

The file is TOML. A `config.yaml` from an earlier build is no longer read; copy its settings
into `config.toml`.

- Ollama: run `ollama serve` and `ollama pull <model>`; no key needed.
- LM Studio: start its local server (port 1234).
- spark: local provider at port 8095.

`model` may be omitted to use the first served model. If you set it, it must match an id from
`curl <url>/models` exactly; otherwise Symbiote stays in Tier 0 and logs why.

For hosted providers, put the key in an environment variable and name it with `key_env`:

```toml
[llm]
selected = "hosted"
endpoints = [
  { id = "hosted", url = "https://provider.example/v1", key_env = "MY_PROVIDER_KEY" },
]
```

Never put keys in the file or in the URL — URLs with `?query` are rejected. Saves are picked up
within ~5 seconds; a bad edit is rejected and the previous config stays live.

## The window

The terminal is on the left. Under it is the **drawer**, and the side pane is on the right.

**The look.** By default each part of the window floats as a pane of glass over a quiet street
at dusk: out-of-focus lights, slow smoke, and now and then late sun down an alley. The sun comes
out when a slice passes, and a red sign across the street buzzes while the probe is failing.
With macOS **Reduce motion** on (System Settings → Accessibility → Display), the street holds
still. For the season, Settings ▸ **Appearance** ▸ **Holiday window** (`look = "holiday"`) swaps the
street for dim, out-of-focus Christmas lights that sway when the wind picks up, faint snow, and frost
that creeps in from the window's edges and melts back. A passing slice thaws it a little; a failing probe makes one red bulb
flicker. To go back to panes over your blurred desktop, open Settings ▸ **Appearance** and choose
**See-through** (or set `look = "see_through"` under `[ui]` in the config file).

**The drawer** has four tabs: **Map**, **Help**, **Practice** and **Probe**. The tab row is always there; the
drawer itself stays closed until you open it, so the terminal keeps its rows. Click a tab to open
the drawer on that tab, and click the same tab again to close it. Each tab shows one card at a time;
use ‹ › to page. A dot on a tab means a new card arrived there. A new card never opens the drawer by
itself, because you may be typing in the terminal. Your own actions do open it: **Show map**,
**Practice**, **Show hint**, `/diagram` and `/drill` open the drawer on their tab. **Run probe** is
the exception: it never opens the drawer or moves your keyboard focus.

- **Map:** the architecture map floats over the terminal as a card, with the assistant's map
  notes beside it. Drag its header to move it and its corner to resize it; it reopens where you
  left it, even after a restart. Scroll to pan, ⌘-scroll or **−**/**+** to zoom, **Fit** (or a
  double-click) to see it all. Click a file to focus it: its neighbours stay lit and the rest dims;
  **Center** goes back to it. After a click on the card, ⌘0 fits, ⌘= and ⌘- zoom (also in the View
  menu), and Esc clears the focus. **×** closes it.
- **Help:** the hint, assistant cards, and the shape of the fix.
- **Practice:** practice questions and the practice offer.
- **Probe:** a second shell, used only by **Run probe**. It starts the first time you click Run
  probe, in your project folder, with the same shell setup as your terminal. Your own terminal is
  never typed into. Each run puts a dot on the tab; open it to see the full output. You can type in
  it too.

**The side pane**, from top to bottom:

- **Status band:** a full-width band across the top whose colour is the probe result — red
  **Failing**, green **Passing**, amber **Running** or **Verifying**, grey **Not run yet**. The
  word is large with **Run probe** beside it; under it, the probe command with **Copy**; at the
  bottom of the band, the first useful line of the failure. Run probe runs the command in the
  drawer's Probe shell and the band turns red or green when it finishes. While a run is in progress
  the button reads **Running…** and a second click is ignored.
- **Task:** what the slice asks for, the **Next:** step, **Show hint** (until the hint is showing
  or the probe is green), and your progress (✓ done, ● now, ○ to do). When a quiz is waiting, a
  **Take the quiz…** button opens it in its own window over the app; after you answer, **Continue →**
  closes it and moves on.
- **Say:** the words for this slice. Click to open the glossary: this slice's words and your latest
  story on the left, the terms you've earned on the right (newest first, a page at a time).
- **Ask:** questions to the assistant (Tier 1). Type `/` to see the commands. A long answer comes
  in pages: **‹ Back** and **Next ›** under it.

## Capstone board

Some work can't be checked by a lesson's test: writing the program itself, connecting a real client,
killing it to see what happens, showing it to someone. That work is on the board. Open it with
**Capstone 0/12** beside the track's name, or **View ▸ Capstone…**. It never opens by itself.

- **Steps** are on the left; the selected one shows why it matters, what to do, and when it is done.
  A dim step comes after a lesson you haven't passed, but you can read ahead.
- **Run check** runs the step's command in the Probe tab and shows the result on the step. Running it
  in your own terminal works too, once the step is started. A passed check never finishes a step:
  you do, with **Done**.
- **Messages** are per step (all of them under *Whole project*). **Ask assistant** gets an answer from
  the connected assistant on the board.
- The link in the header turns amber when something waits for you: "1 to review · 2 new".

The board is `CAPSTONE.md` in your project, so you can edit it in any editor, and any agent can use it.
**Copy brief for an agent** copies a prompt that tells an agent where the board is and how to write on
it. Agents use these commands (`$SYMBIOTE_BIN` is set in Symbiote's terminal):

```sh
"$SYMBIOTE_BIN" capstone                                      # show the board
"$SYMBIOTE_BIN" capstone say "Look at main.go" --as codex --on main-binary
"$SYMBIOTE_BIN" capstone set main-binary review --as codex    # ask you to check it
"$SYMBIOTE_BIN" capstone wait --as codex                      # wait for your answer
```

With these commands an agent can't mark a step done or write as you. Anyone who can edit the file can,
so read a check's command before you run it. A project started before this version has no board until
you press **Create CAPSTONE.md**.

## Reference

Short, example-first pages for the moment you are stuck, so you don't have to leave the app: Go, Rust
and TypeScript, everyday tools, APIs, networking, operating systems, data, computer science, and
**Craft**, the things people usually learn only from experience. Every page links to the official
documentation when you want the whole story. It all works offline.

You rarely need to go looking:

- **You'll need** in the task card lists up to three pages for the lesson you are on.
- **Explain** appears under a failing probe when Symbiote recognises the message. It says in one
  sentence what the message means and opens the page about it.
- **⌘/** opens the **Reference** tab under the terminal with the cursor in its search field. Type what
  you would ask a colleague ("undo last commit", "undefined", "port in use"); the best page shows as you
  type. Esc clears the search, and Esc again returns you to the terminal. ⌘/ again closes the tab.

**Reference** in the header and **View ▸ Search Reference** do the same as ⌘/. Pick a topic on the left
to see its contents. **Open large** shows the same page in a window.

With an assistant connected, **Ask the assistant** under the search sends your words as a question. The
matching pages go with it, so the answer starts from them; it appears in the Focus pane as usual.

In the terminal: `"$SYMBIOTE_BIN" ref select` prints the best page, and `"$SYMBIOTE_BIN" ref` lists them.

## Pair mode

Off by default. Click **Pair: off** under the Focus input, or use Settings ▸ Features. Symbiote then
follows your steps like a colleague beside you, and leaves a short note under the task when one is worth
making. Most of the time it says nothing. A note never opens anything or takes the keyboard; **×** puts
it away.

- **Tips** need no assistant: a risky command (`git push --force`, `rm -rf` with a variable), the same
  failure three times, a long command you keep retyping.
- **Assistant** notes need one connected. It is asked only after you have saved real changes and then
  paused for 20 seconds, at most once every 90 seconds and 15 times an hour. The line under the input
  shows how often it has looked and roughly how many tokens that took.

What an assistant is sent is under Privacy. Notes can be wrong, like anything a model writes.

## Challenges

Interview problems by topic, for the fundamentals your course doesn't stop to explain. Open the window
with **Challenges** in the header, or **View ▸ Challenges…**. It never opens by itself, and nothing in
it counts for or against your course.

- **Topics** are on the left with their problems: ✓ solved, ● started, ○ new. A topic's page says when
  to reach for the idea and what it costs. **review** beside a topic means it is time to come back.
- **Solve in** Go, Rust, TypeScript or Python, whichever you have installed. **Start** opens the
  challenges folder (`~/Symbiote/challenges/`) with its own shell; your course keeps running. Write
  your solution in the file named on the band. Opening a problem again never overwrites it.
- **Run samples** tries the examples on screen. **Submit** also runs hidden cases, some of them big
  enough that a slow idea ends in **Too slow**. The first case that fails is shown when it is small.
- **Show hint** and **Show approach** work without an assistant. If you open the approach before
  solving, the topic comes back for review sooner.
- **Timed test:** an easy and a medium problem, 45 minutes, no hints and no assistant. End it any time.

With an assistant connected you also get:

- **Write an easy one / a medium one** under a topic's page. Symbiote runs the assistant's own solution
  against a slow, simple one and against deliberate mistakes, and shows the problem only if they check
  out. That can take a few minutes, and it says so if the problem was rejected.
- **Defend it** after you solve one: an interview question about your code, and a grade for the answer.

To go back to your course, click **Tracks ▾** in the header. Programs the assistant writes to check a
problem run in the macOS sandbox. Your own solution runs like anything you start in the terminal.

## Architecture map, practice and experimental features

**Show map** (in the drawer's Map tab) draws how your project's Go, Rust or TypeScript files depend on each
other — it is built locally from your files and works offline. It is on by default. It never maps
your home folder or `/`, and never looks inside Documents, Desktop, Downloads or Library; open a
project folder instead. With an assistant connected (Tier 1), Show map also asks for a short note on
the seams between files — that request sends file paths and the usual learner context (see Privacy).

Once you have finished a slice, the Practice tab also shows **Topic** buttons: the current slice's
topics, then those of finished slices. Without an assistant each opens a question that comes with
Symbiote; with one, the assistant writes it.

**Practice** (in the drawer's Practice tab) shows a practice question for the current slice. It never counts
toward the slice — the card says so — and your answer stays in the app. With an assistant
connected, `/drill <topic>` asks it for a practice question on any topic and `/diagram <topic>`
for a small concept diagram (both labelled "(assistant)"). If you get stuck on the same failure,
Symbiote may offer practice once per slice; it never does right after you return from a long break.
Practice is on by default.

**Assistant cards** (Tier 1 only): when you ask a question, `/hint` or `/wait-what`, the
assistant may add a small card (steps, a practice question or a diagram) to the drawer's Help,
Practice or Map tab; the tab gets a dot.
These cards are titled "(assistant)", never replace the map or practice cards, and are the first
to go when the drawer is full. Model-written practice questions say "Assistant-written — may be
wrong." Nothing the assistant pins counts toward the slice. On by default.

### Run probe on save

Off by default. Turn it on in Settings ▸ Features, and saving one of the slice's files (or a file of
the same type beside it) runs the probe in the background; the result shows on the band. Nothing is
typed in your terminal. Saving again and again on the same error doesn't count as being stuck; three
minutes on one error, or two runs you start yourself with an edit between them, still do.

### Turning features on and off

The first three are on by default; set any of them to `false` to hide it:

```toml
[flags]
generative_aids = true    # assistant cards (Tier 1 only)
architecture_map = true   # Show map (on by default; set false to hide it)
education = true          # Practice, /drill and /diagram (on by default)
probe_on_save = false     # run the probe when a lesson file is saved (off by default)
pair_mode = false         # short comments on your steps (off by default)
```

Change them by editing this file; only the operator should do so.

## Commands in the Focus input

- `/hint`: the smallest unblocking nudge. With an assistant connected, the first `/hint` is its
  nudge, and a second `/hint` (or getting stuck) adds the slice's own hint, which is usually the
  fix itself. Without an assistant there is no input bar: **Show hint** (under the task) shows
  the slice's hint right away, and it also appears when you get stuck. Show hint works with an
  assistant too, like typing `/hint`. "Stuck" means the probe failed the same way twice with an
  edit to the task's files in between: re-running it just to read the red doesn't count. Once you
  have the hint, it stays until the probe goes green or you move on, even if you quit and reopen.

Saving a file doesn't run the probe unless **Run probe on save** is on; otherwise you run it (Run
probe, or the command in your terminal).
- `/wait-what` — re-explain the current obstacle in plain English, using only your glossary terms.
- `/mock` — one interview question grounded in your code; your answer is graded.
- `/next` — park this slice without penalty and move on.
- `/retro` — up to 3 environment improvements (aliases, flags, hooks) as copyable snippets.
- `/drill [topic]` — a practice question from the assistant (never graded); opens the drawer on Practice.
- `/diagram [topic]` — a small concept diagram; opens the drawer on Map.

## Troubleshooting

Bundled-app logs are at `~/Library/Logs/Symbiote/<component>/<date>.jsonl`. Search for
`health_check` (pass/fail plus reason for the endpoint check) and `config_rejected` (bad edit).
To see the live config:

```sh
/Applications/Symbiote.app/Contents/MacOS/symbiote control get
```

Nothing inside `.symbiote/` needs editing by hand.

## Privacy

Everything runs locally. Learner context is sent only to the endpoint you configure. In Tier 1
that context is part of every assistant request: the current slice, the contents of its target
files, the latest failure output, and your glossary terms — including the map-notes request that
**Show map** makes (which also sends the map's file paths). The map itself is built locally and
never sends file contents. In the challenges folder it is the open problem, your solution file and
the last result instead, with the failing case if one is on screen. The other hidden
cases are never sent.

Questions, hints and explanations also carry the reference pages that match; those come with the app.

With **Pair mode** on, each look sends the goal, what changed in your source files (at most about 3,000
characters), the last probe error, the names of well-known programs you ran (`git push`) with their exit codes, and its own
earlier notes. A source file or error that mentions a password, token, key or other secret is left out
whole, so pair mode stays quiet about that file. Settings files such as `.env` are never read. This is a
safety net, not a guarantee: don't keep secrets in source code. Whole commands, and anything else the
terminal printed, are never sent. With Pair mode off, none of this is.
