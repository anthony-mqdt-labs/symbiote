# UX epic: design brief

Status: **proposal** (2026-12-02), for the operator to choose a direction. Audit source: the
baseline gallery (`docs/ux-baseline/`) and the catalogue (`docs/UX-STATES.md`). The contract still
applies: every wired item survives or changes on purpose (`docs/UX-EPIC-PREP.md`).

## Subject, audience, job

- **Subject:** a terminal-first coding tutor. One real project per track. Each slice is a failing
  probe that the learner turns green in their own editor and shell.
- **Audience:** a junior developer at a terminal, mid-task. Their attention is on the error and
  their editor, not on the side pane.
- **Primary job of the pane:** answer three questions at a glance. Is it red or green? What do I do
  next? Where is help if I'm stuck? Everything else is reference.

## Audit: what the baseline shows

1. **The core loop barely shows.** Red and green differ only in a small badge in the corner of the
   task card. The probe result, the thing the whole product is built around, has the least visual
   weight of anything on screen (`go_tier0/02` vs `05`).
2. **One endless column.** Focus, task, hint, error, shape, buttons, aids, map and glossary stack
   in one scroll. The "Pinned: Map notes ↓" notice exists because new cards land below the fold
   (`go_tier1/05`). The map, a diagram, is squeezed into the narrowest region.
3. **The terminal is ~60% of the window and mostly empty**, while the pane overflows.
4. **Template chrome everywhere:** each region is the same rounded card with an all-caps label
   (TASK LIST, GLOSSARY & SPEECH, FOCUS, SHAPE, HINT). Hierarchy comes from labels, not from layout.
5. **Two "run" actions:** "Run in terminal" (types the probe into the shell) next to "Run probe"
   (the daemon runs it). Learners can't tell which counts.
6. **Machine words reach the learner:** `00-anchor ·` in the title, "Ring 0 · anchor", the
   "tier1 · fake-model" pill, "Tier 0", and slash commands listed in a placeholder string.
7. **The glossary takes space before it has content** (picker state: two empty-state sentences).
8. **Gaps the epic should decide:** no hint path at Tier 0 (only a stall shows it), and no way to
   choose a practice topic from the button (`docs/UX-STATES.md`, known gap).

## Directions

All three keep the terminal on the left and the full catalogue. They differ in what the pane is
*for*.

### A. Probe rail (recommended)

The probe result becomes the pane's spine. A full-width status band at the top: the probe command,
red/green as the band's own colour, the error pointer underneath. Below it, one "Next" line from
the steps. Help (hint, assistant cards, practice) and Map move into **one dock with tabs**, so new
cards replace rather than stack. The glossary becomes a slim strip of chips that expands on click.

```
┌ terminal ───────────────────┬ ▌RED  go test -run TestValidate ./queue/      [Run] ┐
│                             │   validate_test.go:21: Validate("") = <nil>         │
│                             │ Next: edit queue/validate.go until the probe is green│
│                             │ ○ read the red  ● edit  ○ go vet  ○ gofmt           │
│                             ├ Help · Map · Practice ──────────────────────────────┤
│                             │  (one card at a time; ‹ › to page)                  │
│                             │                                                     │
│                             ├ say: sentinel error · errors.Is · input validation ─┤
│                             │ Ask, or type / for commands                         │
└─────────────────────────────┴─────────────────────────────────────────────────────┘
```

- **Changes:** red/green owns the colour of the band, so the loop is visible from across the room;
  one Run button; overflow goes away by design; the Focus input moves to the bottom like a chat line
  and lists commands on `/`.
- **Risk:** the tabbed dock hides an assistant card that arrives while another tab is open. It
  needs an unread dot, which replaces today's "Pinned ↓" notice.

### B. Lab notebook

The pane becomes a timeline of the slice: kickoff, each probe run (red, red, green), hint, review,
quiz. The current state is pinned on top. It reads like a record of the learner's own work and
makes `/retro` natural.

- **Gains:** progress is visible, and reviewing history is free.
- **Risk:** the most-needed information (current red, next step) competes with history. It's a
  bigger change to the state model: the catalogue stays the same, but views need event history the
  daemon doesn't send today, so it needs **protocol changes**.

### C. Split instrument

Use the empty terminal area: a bottom drawer under the terminal holds Map and assistant cards at
full width. The right pane keeps only Focus and the task.

- **Gains:** the map gets room, and the pane never overflows.
- **Risk:** it takes rows from the terminal, the learner's real workspace. The drawer competes with
  the shell output it's meant to explain.

## Visual system (for A; adapt for B or C)

- **Colour comes from the test runner, not from brand.** Neutral graphite UI (`#1c1d21` pane,
  `#2a2c31` rules, `#e6e4df` text, `#9a9890` secondary). Colour is reserved for state:
  - probe red `#e5484d`, green `#30a46c`, running `#f0b429`;
  - assistant content gets one distinct hue, `#7c8cff`, so "the model said this" is always
    recognisable.
  - Nothing else is coloured, so colour always means something.
- **Type:** keep the terminal's monospace for code and commands. UI text in the system font (SF
  Pro) at three sizes only (13/15/20). Sentence case. **No all-caps labels:** regions are told apart
  by position and rules, not by eyebrows.
- **One memorable thing:** the status band. Everything else stays quiet.
- **Words:** the slice title without its id; "Ring 0 · anchor" becomes "Part 1 of 6"; the tier pill
  becomes "Offline" / "Assistant: gpt-…"; one "Run probe" button that runs in the terminal so the
  learner sees the output (this merges the two actions; it needs a decision on which one counts).

## Decisions needed from the operator

1. Direction: **A**, B or C. B means protocol work.
2. Merge "Run in terminal" and "Run probe" into one action? Recommended: yes, run in the terminal.
3. Tier 0 hint path: add a "Show hint" button at Tier 0? Recommended: yes, behind one confirm,
   because the hint is often the whole fix.
4. Practice topic picker: build it, or keep `/drill <topic>` only? Recommended: keep `/drill` only.
