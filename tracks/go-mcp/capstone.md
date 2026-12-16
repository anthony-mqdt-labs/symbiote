# Capstone: Agent tool server

Turn the packages from the lessons into a server an agent really uses, then learn to show it in five minutes. Start with one binary. Not in this project: Kubernetes, Raft, exactly-once delivery, OAuth, more than one split.

## First demo
- [ ] main-binary: Write the server program yourself
  After: 06-http-server
  Why: The lessons gave you stubs. Here you decide the layout, as you would at work.
  Do: Create `cmd/toolserver/main.go`: one tool in a Registry, a Runner, `mcpsrv.New`, `mcpsrv.Handler`, an `http.Server` on 127.0.0.1:8080 (address from an environment variable).
  Do: Set ReadHeaderTimeout. On SIGTERM (`signal.NotifyContext`), call Shutdown with a deadline so running calls can finish.
  Do: Log with `slog` as JSON: start, stop, each call's tool, duration and outcome. Never the arguments.
  Check: `go vet ./cmd/toolserver ./...`
  Proof: The server starts, answers /healthz, and lets a slow call finish after Ctrl-C.
- [ ] real-client: Connect a real MCP client
  After: 06-http-server
  Why: The tests use the SDK's own client. Someone else's client is the first honest test.
  Do: Start your server and add http://127.0.0.1:8080/mcp to a client you use. In Claude Code: `claude mcp add --transport http toolserver http://127.0.0.1:8080/mcp`
  Do: Ask it to use your tool without naming it. If it does not, improve the description.
  Proof: The client lists your tool and calls it, and you see the call in your server's log.
- [ ] check-args: Refuse wrong arguments before a slot is used
  After: 06-http-server
  Why: A model sends wrong arguments often. A clear error lets it correct itself.
  Do: Validate args against the tool's InputSchema with `github.com/google/jsonschema-go` (the SDK already brings it). Return a tool error that names the field.
  Do: Write the test first: a wrong call must never reach the Runner.
  Check: `go test -race ./...`
  Proof: The client gets an error it can act on, and the test shows that no slot was used.

## The real system
- [ ] real-tools: Offer three tools worth calling
  After: 12-tool-caller
  Why: An echo tool shows nothing. These three show a cache, a boundary, and untrusted input.
  Do: A read-only lookup that is slow on purpose, so a cache hit is easy to see.
  Do: A file search that cannot leave one folder (`os.OpenRoot`).
  Do: A web fetch with `fetch.Client()` and a size limit. Its text is data, never instructions.
  Check: `go test -race ./...`
  Proof: All three work from your client. A path with `..` and a localhost URL are refused.
- [ ] wire-caller: Put app.Caller behind the server
  After: 12-tool-caller
  Why: This is the design you will be asked to walk through.
  Do: Pass a closure over `app.Caller` to `mcpsrv.New`. Use one fixed user name until there is real login.
  Do: Make the same call twice, then read the event log.
  Check: `go test -race ./...`
  Proof: The second call is a `tool.cached` event and clearly faster.
- [ ] dashboard: Show the events live in a browser
  After: 11-event-consumer
  Why: This joins your frontend skills to the backend, and makes the demo visible.
  Do: Add GET /events as SSE. Use the offset as the event id, so a reconnect goes on from Last-Event-ID.
  Do: One plain HTML page, no framework. Insert values with textContent, never innerHTML.
  Proof: Restart the server while the page is open. The numbers end up right, with nothing counted twice.

## Run it like production
- [ ] split-worker: Move the runner into its own program
  After: 12-tool-caller
  Why: A heavy tool should not slow the server down. One split you can defend is worth more than six you cannot.
  Do: Write the reason in the README before the code. If you cannot, keep one binary and write that instead.
  Do: `cmd/worker` serves calls over HTTP. The server's closure calls it, and passes the deadline on.
  Do: Retry only read-only tools, with backoff and jitter.
  Check: `go test -race ./...`
  Proof: The same client works with no change. With the worker stopped, a call fails fast with a clear tool error.
- [ ] compose: Start everything with one command
  After: 12-tool-caller
  Why: A reviewer gives you one command's worth of patience.
  Do: A multi-stage Dockerfile that ends in a small image and a user that is not root. Pin the base images.
  Do: `compose.yaml` with health checks, and a volume for sessions and events. Publish ports on 127.0.0.1 only.
  Check: `docker compose config --quiet`
  Proof: `docker compose up` works from a clean checkout, and sessions are still there after `down` and `up`.
- [ ] trace: Follow one call through both programs
  After: 12-tool-caller
  Why: "How do you debug this in production?" is always asked.
  Do: Pass `traceparent` from the MCP request's _meta on to the worker, and add the trace id to every log line. Use OpenTelemetry once plain logs are no longer enough.
  Do: Add /metrics with calls, errors and duration per tool.
  Proof: Search both logs for one trace id and tell the story of that call.
- [ ] break-it: Kill the worker in the middle of a call
  After: 12-tool-caller
  Why: You will be asked what happens. Say what you saw, not what you hope.
  Do: Start a slow call, stop the worker, and watch the client, the logs and the event log.
  Do: Write down what you expected and what happened. Fix what was worse than you can accept.
  Proof: The server still answers, the caller gets an error it understands, and no event is wrong.

## Get hired with it
- [ ] show-it: README and a five-minute demo
  After: 12-tool-caller
  Why: Most people read the README and nothing else.
  Do: Lead with one diagram and the commands. Then the trade-offs, and what breaks first at scale. Claim nothing you have not measured.
  Do: Demo: list tools, a slow call, the cached one, a refused URL, the live events, a restart. Time it twice.
  Do: Run `go vet`, `go test -race` and `govulncheck` from a clean checkout, following only the README.
  Proof: A stranger gets it running, and the demo ends inside five minutes.
- [ ] explain-it: Explain it without looking
  After: 12-tool-caller
  Why: The code gets you the interview. This gets you the job.
  Do: Answer aloud, without notes: why at-least-once and not exactly-once? Why stateless HTTP? What does the cache key cover? What can a fetched page do to you? What breaks first at ten times the load?
  Do: Delete one package you are unsure about and write it again from its tests.
  Proof: You can draw the path of one request on paper and defend every box.

## Board
