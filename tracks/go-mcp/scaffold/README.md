# Agent tool server

An MCP server in Go, built one verified lesson at a time.

- `tool/` what a tool is, and the list of them
- `run/` runs tools with a limit and a deadline
- `mcpsrv/` speaks MCP
- `cache/`, `session/`, `events/` what the server remembers
- `fetch/` an HTTP client that is safe to point at any URL
- `app/` one tool call, start to finish

Work that no lesson can test is on the board in `CAPSTONE.md`.

The MCP SDK is pinned in `go.mod` (v1.9.1, protocol 2026-07-28). Go downloads it the first time a
lesson needs it (lesson 05), so be online for that one.
