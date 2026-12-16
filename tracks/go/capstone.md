# Capstone: Durable job queue

Turn the queue package into a service that loses no accepted job, then show what happens when you kill it.

## Make it run
- [ ] main-binary: Write the service yourself
  After: 09-graceful-drain
  Why: The lessons gave you stubs. Here you decide the layout, as you would at work.
  Do: Create `cmd/queued/main.go`: POST /jobs decodes with DecodeJob, appends to the job log, then enqueues. Listen on 127.0.0.1.
  Do: Answer 202 only after the job is on disk, and 503 when the queue is full.
  Do: On SIGTERM, stop accepting and drain with a deadline.
  Check: `go vet ./cmd/queued ./...`
  Proof: You post a job with curl and see it handled in the log.
- [ ] kill-it: Kill it while it works, and lose nothing
  After: 09-graceful-drain
  Why: "Durable" is a claim until you have pulled the plug.
  Do: Post 100 jobs from a script that records every 202. Send `kill -9` halfway, and start the service again.
  Do: Compare the accepted ids with the handled ones. Explain every job that ran twice.
  Proof: No accepted job is missing, and you can say why a repeat is possible and harmless.
- [ ] load: Show the backpressure
  After: 09-graceful-drain
  Why: Every queue has a limit. Good ones say so.
  Do: Send more jobs than the workers can take, and watch memory, the 503s and the time each job waits.
  Check: `go test -race ./...`
  Proof: Memory stays flat and callers are told to slow down.

## Show it
- [ ] show-it: README and a five-minute demo
  After: 09-graceful-drain
  Why: Most people read the README and nothing else.
  Do: One diagram, the commands, the trade-offs, and what breaks first at scale. Claim nothing you have not measured.
  Do: Demo: post, full queue, `kill -9`, restart, nothing lost. Time it twice.
  Proof: A stranger gets it running from a clean checkout, and the demo ends inside five minutes.
- [ ] explain-it: Explain it without looking
  After: 09-graceful-drain
  Why: The code gets you the interview. This gets you the job.
  Do: Answer aloud, without notes: where can a job run twice? Why fsync before the 202? What if two copies of the service run? When would you use a ready-made queue instead?
  Proof: You can draw the life of one job on paper, including every crash point.

## Board
