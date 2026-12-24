# Writing a bundled course

How a course in `tracks/<id>/` is made, and what building `go-mcp` (2026-12-15) taught us.

## What goes where

| It can be proven by | Put it in | Example |
|---|---|---|
| one test, in seconds, offline | a lesson (`slices/NN-slug/`) | cache expiry with a fake clock |
| only a person, another program, or minutes | a step in `capstone.md` | connect a real MCP client, kill the worker |
| nothing you can name | nowhere yet | "understand distributed systems" |

`capstone.md` is copied to the learner's project as `CAPSTONE.md` (format: `crates/core/src/capstone.rs`).
A step needs Why, Do and a Proof the learner can see. Give it `After:` unless it makes sense on day one,
because the board suggests the first step that is ready.
A Check must fail before the work exists: `go build ./...` passed on an empty project, `go vet ./cmd/toolserver ./...` does not.

## Order of work

1. Write all the solutions and tests, and run them together. A real library or tool comes first: call
   it before you plan lessons around it.
2. Cut the stubs. `symbiote verify-track <id> --git`: the stub fails its test, the solution passes.
3. **Break the solution on purpose**, once for every mistake a lesson names, and run its test. It must
   go red with a message that helps. This is the step verify-track can't do for you.
4. Write the lesson text, from the code that exists. Do the drills ("remove this line, what fails?").
5. Dry-run the capstone's first steps with only what the lessons leave behind.
6. Run the solutions 15 times with `-race`, to find tests that depend on timing.

## What building go-mcp showed

- **Step 3 found three faults that verify-track passed:** a drill whose deleted line changed nothing
  (Go's own address methods already see through `::ffff:`), a lost slot that hung for 40 s instead of
  failing with a reason, and a drill that described a failure other than the real one. Give every
  test that can block its own short deadline.
- **A lesson can change code the learner wrote earlier.** Ship only a new test (`04-safe-calls`). The
  daemon refuses a lesson that would overwrite an edited file, so don't ship that file.
- **Teach from what they know.** Each lesson opens with the TypeScript way, then Go's, with an example
  that is not the answer. That text is now shown with an assistant connected too.
- **Pin dependencies in the scaffold** (`go.mod` and `go.sum`), and say which lesson downloads them.
- **One split you can defend beats six.** The plan had six services, replication and gRPC. They became
  one binary, and one board step that asks for a reason before splitting it.

- **Step 3 on the 30 older lessons** (52 deliberate mistakes) found two drills that promised a red test
  and got a green one. `ts/03` also taught something untrue: deleting from a Set while looping over it
  is safe, adding is not. `go/05` had no test at the limit its drill was about. Both are fixed, and
  `ts/02` now refuses a number too big to be exact. The Rust track had no gap.

## Writing a challenge

A challenge is a stdin/stdout problem in `challenges/<topic>/<id>/`: `problem.toml`, `solution.go`,
`brute.go` (slow and obviously right) and one `wrong-*.go` for each mistake it should catch.

1. Write the statement in your own words. Never copy a question from a certification or a site.
2. Write the solution, the brute force and the wrong programs, then the cases. Write a big input as a
   macro (`{ints 100000 0 9 1}`) so the case stays one line.
3. `symbiote verify-challenges <id> --fill` writes the expected outputs. **Read the small ones**: they
   come from your solution, so a wrong idea in both programs would agree with itself.
4. `symbiote verify-challenges <id>` must pass: the solution is right on every case, the brute force
   agrees wherever it finishes, and each wrong program fails a hidden case.

`topic.toml` lists the lesson concepts a topic goes with; that is what links a finished lesson to it.

## Writing a reference page

`reference/<shelf>.md` holds a shelf: `# Title`, a `> ` line about it, `# Section` headings and pages.

```text
## Waiting on several channels {#select}
keys: select, default case, timeout
see: go/channels, go/context
docs: Go spec: Select statements https://go.dev/ref/spec#Select_statements

What it is for in a sentence or two, then the smallest example that shows it.
```

- `keys` are the words people type before they know the right one, error text included.
- Write what a colleague would say: when to use it, what bites, what people really do. The official
  documentation has the rest; link it.
- Code blocks are `go`, `rust`, `ts`, `sh` or `text`, at most 92 characters wide. A line that starts
  with `//# ` is compiled but not shown, for the setup an example needs.
- `lessons.toml` lists up to three pages for each lesson ("You'll need"). A new lesson needs a line.
- `errors.toml` turns an error message into a sentence and a page. Each rule carries a real example.

`python3 scripts/check-reference.py` checks ids and links between pages and compiles every example;
`--links` also asks every documentation address. Run it after any change (about 20 seconds).

## Checked by tests

`every_error_rule_recognises_its_own_example` and its neighbours in `reference.rs` (pages, lessons and
error rules agree; common searches find the page people mean),

`the_library_is_well_formed` (every challenge parses, with its programs; run `verify-challenges` for
the answers),
`bundled_capstones_are_well_formed` (every track has a board; its steps and lesson ids are valid),
`verify-track all --git`, `track_format_test`.

## Later, only when a learner runs into it

- Step 3 is done by hand. Put it in `verify-track` when a second course needs it.
- The board is one file on one machine, with no links or images in messages.
