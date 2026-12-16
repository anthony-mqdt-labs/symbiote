# Capstone: kvlog

Turn the kvlog library into a command-line store you can crash on purpose, and prove what survives.

## Make it run
- [ ] cli: Write the command-line program yourself
  After: 09-snapshot-checkpoint
  Why: The lessons gave you stubs. Here you decide the layout, as you would at work.
  Do: Create `src/main.rs` with `get`, `put` and `checkpoint` on a data folder. Use only the standard library.
  Do: Say "stored" only after `File::sync_all`. Errors go to stderr with a non-zero exit code, never a panic.
  Check: `cargo clippy --quiet --bin kvlog -- -D warnings`
  Proof: You put a value, close the terminal, and get it back.
- [ ] crash-it: Cut the log at every byte
  After: 09-snapshot-checkpoint
  Why: "Crash-safe" is a claim until you have tried every place it can break.
  Do: Write an integration test that copies a log, truncates it at each length, opens it, and compares the result with the records that were complete.
  Do: Do the same with one flipped byte. Tell apart "dropped the last record" and "refused to open".
  Check: `cargo test`
  Proof: No length makes it panic, and no acknowledged record goes missing without an error.
- [ ] measure: Measure what a sync costs
  After: 09-snapshot-checkpoint
  Why: Every store trades speed against safety. Know your own numbers.
  Do: Time 10,000 puts in a release build: a sync for each one, and one for every 100.
  Do: Write down what a user could lose in each mode.
  Proof: Two measured numbers in the README, with the machine they came from.

## Show it
- [ ] show-it: README and a five-minute demo
  After: 09-snapshot-checkpoint
  Why: Most people read the README and nothing else.
  Do: The record layout as a diagram, the commands, the trade-offs, and what breaks first as the data grows.
  Do: Demo: put, damage the file, recover, checkpoint. Time it twice.
  Proof: A stranger gets it running from a clean checkout, and the demo ends inside five minutes.
- [ ] explain-it: Explain it without looking
  After: 09-snapshot-checkpoint
  Why: The code gets you the interview. This gets you the job.
  Do: Answer aloud, without notes: why borrow in get and own in put? What does the checksum not catch? What if the crash comes between writing the snapshot and truncating the log? How would you allow two writers?
  Proof: You can draw the file on paper and point at every place a crash can happen.

## Board
