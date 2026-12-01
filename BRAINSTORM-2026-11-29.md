# Brainstorm — 2026-11-29: Evidence should change what the app shows

Working notes for Symbiote's next planning stage: **directions, potential features and a guiding
vision for Symbiote only**. Other projects were consulted as prompts; this document is not an
evaluation of their merits. Items marked *approved* or *direction set by you* are settled;
everything else is an idea to test. Nothing here is scheduled or designed in detail. The canonical
open-decisions list is in [STATUS.md](STATUS.md#open-decisions).

## The takeaway

> **Make the learner produce evidence, and let the evidence change what the app shows next.**

"Map" was the metaphor used in the conversation. It is **not** a schema, a data structure or a
feature commitment. The shape that takes — if any — has to be discovered from real use.

## Guardrail established in this session

> We don't want to pre-emptively add data structures before the structure of the data has been
> proven. A data structure is a solution for a problem space we haven't encountered yet. The data
> and the app don't exist fully yet.

In plain words: a *data structure* is a fixed way of storing information — like choosing the
columns of a spreadsheet before you know what you want to track. We do not want to choose the
columns yet.

Consequences for anything in this document:

- No new node/edge/prerequisite schema, no projection of `events.jsonl` into a graph, and no
  "personal knowledge graph" feature until actual sessions show the need for it.
- Phase 2 diagrams remain deferred **except for the three features accepted on 2026-11-30**
  (generative aids, live architecture map, education diagrams). Diff review cards and the broader
  diagram family are still out of scope. Any eventual shape comes from observed problems, not an
  analogy to another project's UI.
- Reuse existing state (`state.json`, `events.jsonl`, SRS metrics) as-is. Do not invent a layer
  above it to make a future feature possible.

## Context consulted (prompts only)

`~/Repos/vibes/atlas/` and `~/Repos/vibes/meta-engine/` docs, and the forge READMEs, were read
during the conversation. Their status, architecture and numbers are **not** conclusions here;
see `STATUS.md` for Symbiote's own verified state.

## Who is who in these notes

- **You** — the learner using Symbiote.
- **Your terminal** — the left half of the app. Your real shell, your real files, your own commands.
- **The workspace** — the right half of the app. It shows your current step, the words to use, and your drill.
- **The assistant** — the AI in the workspace. It writes hints and suggestions. Its words are not proof.
- **The checker** — the quiet part of Symbiote that runs the test in a clean copy of your project. Its result is proof.
- **A slice** — one small task with a test that starts broken and passes when you do the task right.
- **A ring** — a stage of the learning path, numbered 0 through 4.
- **Due** — something you should look at again soon so you do not forget it.

## Directions from the conversation

### 1. Symbiote's home is your real project *(agreed)*

**What this means:** You work in your own project in the left-hand terminal. The workspace on the
right shows what you need *right now* — the step, the word, the drill. The tasks are built around
the project you opened, not picked off a fixed course list. Symbiote only calls a task "done" when
the test passes in a clean copy of that project.

**Why it matters:** Keep this. If Symbiote turns into a dashboard about courses, it becomes a
different product and loses the thing that makes it useful.

### 2. Proof is the thing to protect

**What this means:** Before Symbiote shows you a task, someone has already checked that the task
really starts broken and that a correct answer really makes the test pass. That check is the
strongest thing Symbiote has today.

**Why it matters:** Adding more tracks, more tasks or more rings is an open question, not a goal
by itself. Tasks nobody has checked would weaken the one thing that currently works. Protect the
check first; talk about breadth later.

**Boundary added by you:** The check protects *progress in your project*. A drill you do to
understand a topic is practice, not proof — it must never make a slice count as done. This keeps
the rule intact while leaving room for practice away from the project.

### 3. The assistant's words are not proof

**What this means:** The assistant can write "this is fixed" or "you understand it now." That is
still just writing. You can also say "I get it." That is still just saying. You run commands in
your terminal and watch them turn from red to green — that is your first signal. Then the checker
runs the same kind of test again in its own clean copy, so a stray file or a broken setup cannot
fake a pass.

**Why it matters:** Symbiote should stay a referee, not become a chat window that agrees with you.
The checker, not the conversation, decides what counts as done.

**Where I was too strong before:** I wrote "the test never runs in your terminal." That is not
true — you run tests there all the time, and Symbiote watches. The accurate version is: *Symbiote
does not decide pass or fail from your terminal alone.*

### 4. Symbiote must keep working when the AI is gone

**What this means:** The AI helper can disappear. When that happens, your terminal, the tests, the
drills and the review reminders must still work.

**Why it matters:** This is a promise, not just a backup branch. Symbiote should never become a
program that is half-finished without the AI.

### 5. Symbiote teaches you how to talk about your work

**What this means:** Besides doing the task, Symbiote gives you the exact words people use for it,
the words to avoid, a two-sentence story about what you built, and a quiet nudge when you are ready
to be asked about it in an interview.

**Why it matters:** This is Symbiote's own contribution. It turns "I can code this" into "I can
defend this out loud." Keep it and make it more useful; it is not decoration.

### 6. When you come back, Symbiote orients itself first *(corrected by you)*

**What this means:** Symbiote does not chase you or send reminders. When you open the app, it
notices the time and date, compares them with where you left off, and makes its decision right
then — what to check, what to show, and what your one next step is. If enough time has passed, it
checks that your tools still work and picks up the thread without asking you to catch up.

**Why it matters:** This is the return experience: the app gathers awareness at the moment you
arrive. It is about orientation, not notification. This behavior already exists in a basic form;
the open direction is to make it feel like the app genuinely picked up where you left off, not to
add a new way to contact you. No new stored data and no pestering are needed.

### 7. The work happens in your terminal *(approved)*

**What this means:** You do your work in the left pane. That is your real shell and your real
files. The right pane only helps while you work — it shows the step, the words, the drill. It is
not a place you go to *instead* of working. If you ever find yourself spending time in the right
pane while the code sits still, the app is getting in the way.

**Why it matters:** Symbiote should be a tool beside you, not a destination. The code is the point;
the right pane is there to help you change it.

### 8. Make it installable *(direction set by you)*

**What this means:** Two things, both wanted early:

1. **Replace environment variables with a config file, as soon as possible.** Setup should be a
   file a person can read and edit, not a list of variables in a shell.
2. **Have a CI/CD pipeline from the beginning that builds an installable app.** The pipeline
   exists early, but a build is **not triggered by default** on every change. Builds are
   deliberate — for a release or when asked for — so they do not slow down everyday development.

**Why it matters:** A config file is how a normal person sets up an app. A pipeline that exists
from the start means the "installable" path is exercised and kept working, while deliberately
not building on every commit keeps the development loop fast. This is a direction to act on,
unlike the unproven ideas above.

### 9. Let the AI tune and control the running app *(added 2026-11-30)*

**What this means:** Both the built app and the dev app should be easy for an AI to configure,
tune and control while they are running. The point is to prototype hot fixes live without going
through a full development loop every time.

**How it can work (researched):** hot-tunable configuration with validation, a typed control
channel into the running app, and validated AI proposals. A compiled Rust app cannot rewrite its
own code at runtime, so this makes config, flags, aids and simulated events instant; real code
changes still need a rebuild. The AI may choose only from an operator allowlist of endpoints and
safe knobs — it cannot add a new destination, run commands, or write dotfiles. Keys are never
logged.

**Guardrails:** no stored aid/overlay data; no dotfile mutation; feature flags off until a chunk
is green; the build stays usable every turn. See [ARCHITECTURE-NEXT.md](ARCHITECTURE-NEXT.md).

## Guiding vision (not a spec)

What Symbiote knows about you should change when you prove something. Today that knowledge is
thin and not written down clearly: a task passes, a topic gets a score, a story is saved. A later
version might show that more clearly — as a list, a story, a picture, or not at all. Decide that
after you and other learners have actually used the app, not now.

## Directions (status noted per item)

The installable/config-file direction, AI runtime control, and the three generative-UI features
added on 2026-11-30 are accepted directions. The other bullets are ideas to test, not commitments.

- **Keep the real check**: do not show a task unless its test has been proven to work.
- **Make the talking practice better**: improve the words and the two-sentence story; try them with real learners.
- **Make returning feel like picking up a thread**: orient on open from the gap in time and the last state; no notifications.
- **More or deeper tasks**: open question. Do not decide yet.
- **Make it installable**: config file instead of environment variables; CI/CD that can build an
  installable app, with builds triggered deliberately so development stays fast.
- **Try topic drills, unproven**: if you ask about a topic, or the assistant notices you are stuck,
  let it offer drills and exercises away from the project. They are practice, not proof — they must
  not mark a slice done. Start from the topic of the slice you are already on; do not invent a new
  topic structure yet.
- **Let the AI tune the running app**: config file + typed control channel + validated proposals;
  allowlist only; no live code rewrite.
- **Do not design new storage yet**: let real use show what, if anything, is missing.

## Open questions carried into planning

The canonical open-decisions list is in [STATUS.md](STATUS.md#open-decisions). This record does not
duplicate it. Items marked approved or "direction set by you" above are settled; the remaining
bullets under "Directions (status noted per item)" are observations to test, not adopted features —
except the three added on 2026-11-30 (aids, architecture map, education), which were explicitly
accepted.

## What to observe before designing anything new

- Do learners repeatedly need to know "what's next" or "what's due" in a form the current Task
  List does not give them? What exactly do they ask for?
- Does captured evidence (`events.jsonl`, stories) actually get revisited, and by whom?
- When someone returns after a gap, does the app's opening move feel like it picked up the thread? What is missing?
- Where does the current app feel like a toy? Get that from usage, not from a comparison.

## References

- This repo: [STATUS.md](STATUS.md), [ARCHITECTURE.md](ARCHITECTURE.md), [WORKFLOW.md](WORKFLOW.md)
- Consulted as prompts during the session (not as verdicts): `~/Repos/vibes/atlas/`,
  `~/Repos/vibes/meta-engine/`, `~/Repos/vibes/{sonny,artificer,bastion,keystone,bedrock}/`
