# Capstone: Typed event ledger

Turn the ledger modules into a small service that moves money, and show that it cannot lose or invent any.

## Make it run
- [ ] service: Write the service yourself
  After: 09-expected-version
  Why: The lessons gave you stubs. Here you decide the layout, as you would at work.
  Do: Create `src/server.ts` that default-exports `{ hostname: "127.0.0.1", port, fetch(req) }`: Bun serves it when you run the file. Post an event, read a balance, import a file. No framework.
  Do: Every body goes through your parser first. Turn each typed error into one HTTP status.
  Do: A repeated request with the same idempotency key gets the first answer again.
  Check: `test -f src/server.ts && tsc -p .`
  Proof: You post with curl, repeat the same request, and the balance changes once.
- [ ] persist: Keep the events when it restarts
  After: 09-expected-version
  Why: A ledger in memory is a demo. The events are the truth, balances can be rebuilt.
  Do: `tsc` needs types for file access: add `@types/bun` as a dev dependency with an exact version, and `"bun"` to `types` in tsconfig.json.
  Do: Append each accepted event to a file and sync it before you answer. Replay the file at start.
  Do: Stop the server in the middle of a write and start it again.
  Check: `bun test`
  Proof: After a restart every balance equals a full replay, and a half-written last line does no harm.
- [ ] race-it: Try to spend the same money twice
  After: 09-expected-version
  Why: This is the bug that costs real money, and the one you will be asked about.
  Do: Send 50 withdrawals at once that can succeed only once. Count the successes.
  Do: Explain which check stopped the others, and why one thread alone is not the answer.
  Proof: Exactly one succeeds, and the events add up to the balance.

## Show it
- [ ] show-it: README and a five-minute demo
  After: 09-expected-version
  Why: Most people read the README and nothing else.
  Do: One diagram, the commands, the trade-offs, and what breaks first at scale. Say why amounts are integers.
  Do: Demo: post, repeat, double spend, restart, replay. Time it twice.
  Proof: A stranger gets it running from a clean checkout, and the demo ends inside five minutes.
- [ ] explain-it: Explain it without looking
  After: 09-expected-version
  Why: The code gets you the interview. This gets you the job.
  Do: Answer aloud, without notes: what can the type system not check here? Why events and not a balance column? What does expected version protect? How would you undo a wrong transfer?
  Proof: You can draw the path of one transfer on paper and defend every check.

## Board
