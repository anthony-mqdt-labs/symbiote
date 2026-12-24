# Go

> A small language that makes you say things out loud: errors, copies, concurrency.

# First hour

## Go in one page, from TypeScript {#primer}
keys: syntax, basics, cheat sheet, quick start, declare variable, short declaration, loop, for, if, function, getting started, colon equals
see: go/switch-select, go/structs, go/errors, go/zero-values
docs: A Tour of Go https://go.dev/tour/
docs: Effective Go https://go.dev/doc/effective_go

Read this once, then write code. Everything here has its own page.

```go
package queue // every file starts with its package; a folder is one package

import (
	"fmt"
	"strings"
)

const Max = 10 // Capital first letter = exported. There is no `export`.

type User struct { // like an interface with fields, but it is real data
	Name string
	Tags []string
}

// Name first, type second. Two results are normal: a value and an error.
func Greet(u User, times int) (string, error) {
	if u.Name == "" { // no parentheses, braces required
		return "", fmt.Errorf("greet: empty name")
	}
	out := ""                  // := declares and infers; = only assigns
	for i := 0; i < times; i++ { // `for` is the only loop
		out += "hi " + strings.ToUpper(u.Name) + "\n"
	}
	for i, tag := range u.Tags { // index and value
		out += fmt.Sprintf("%d %s\n", i, tag)
	}
	return out, nil
}
```

What surprises people coming from TypeScript:

- **Unused variables and imports don't compile.** Use `_` to drop a value: `_, err := f()`.
- **No `?:`, no `try`, no default arguments, no `undefined`.** Write the `if`.
- **`nil` is only for pointers, slices, maps, channels, functions and interfaces.** A string is never nil; it is `""`.
- **`gofmt` decides the style.** Tabs, always. Nobody argues about it, which is the point.
- **The end of a line ends a statement.** So the `{` goes on the same line, and a multi-line list needs a comma after its last item.

## switch, select and case syntax {#switch-select}
keys: case, colon, unexpected newline expected colon, unexpected semicolon, default, fallthrough, syntax error, switch statement
see: go/select, go/errors, go/interfaces
docs: Spec: Switch statements https://go.dev/ref/spec#Switch_statements
docs: Spec: Select statements https://go.dev/ref/spec#Select_statements

Every `case` line is a condition **followed by a colon**. The body goes under it, with no braces and no `break`.

```go
//# func demo(status int, jobs chan int, j int) string {
switch status {
case 200, 201: // several values, then a colon
	return "ok"
case 404:
	return "missing"
default:
	return "other"
}
//# }
```

`select` looks the same, but each case is a channel operation:

```go
//# func demo(jobs chan int, j int) bool {
select {
case jobs <- j: // the send itself is the condition; the colon comes after it
	return true
default:
	return false
}
//# }
```

**Reading the errors**

- `unexpected newline, expected :` The colon at the end of a `case` line is missing.
- `non-declaration statement outside function body` Usually a brace closed too early **above** this line. Fix the first error in the list, then run again. The rest are often echoes.

**Good to know**

- Go does not fall through to the next case. You write `fallthrough` if you want it, and you rarely do.
- `switch` with nothing after it is a tidy `if / else if` chain: `case age < 18:`.
- `break` inside a `case` leaves the `switch` or `select`, **not the loop around it**. Use `return`, or a label.

## Zero values and nil {#zero-values}
keys: undefined, null, default value, nil map, assignment to entry in nil map, nil pointer dereference, uninitialized, empty slice, make
see: go/slices-maps, go/structs, go/interfaces
docs: Spec: The zero value https://go.dev/ref/spec#The_zero_value

A variable you don't set still has a value: `0`, `""`, `false`, or `nil`. Good Go types are designed so that this zero value already works.

```go
//# func demo() {
var n int           // 0
var name string     // "", never nil
var list []string   // nil, and ready to use
list = append(list, "a")

var seen map[string]bool // nil: reading is fine, writing panics
_ = seen["x"]            // false
seen = make(map[string]bool)
seen["x"] = true
//# _, _ = n, name
//# }
```

- **Nil slice: fine.** You can range over it, take its `len` and append to it.
- **Nil map: a trap.** `assignment to entry in nil map` means it needs `make` first.
- **Nil pointer: the crash you'll see most.** `invalid memory address or nil pointer dereference` means you used something that was never set. Often you skipped an `err` check a few lines up.
- `sync.Mutex`, `bytes.Buffer` and `strings.Builder` need no constructor. That's this idea at work.

**What experienced people do.** Ask "what does the zero value of this mean?" about every new type. If zero is a valid setting (a price of 0, a timeout of 0), you can't tell it from "not set". Use a pointer, or a second field that says so.

## Structs, methods and pointers {#structs}
keys: pointer receiver, value receiver, asterisk, ampersand, class, this, constructor, copy, mutate, new, method, embedding, inheritance
see: go/slices-maps, go/interfaces, go/zero-values
docs: Tour: Methods https://go.dev/tour/methods/1
docs: Receiver type https://go.dev/wiki/CodeReviewComments#receiver-type

A struct is plain data. Passing it, assigning it or ranging over it **copies** it. A pointer (`*T`) shares it.

```go
type Counter struct{ n int }

func (c Counter) Broken() { c.n++ } // changes a copy, then throws it away
func (c *Counter) Add()   { c.n++ } // changes the caller's Counter

func NewCounter(start int) *Counter { // the "constructor" is just a function
	return &Counter{n: start} // & takes the address
}
```

**Which receiver?** Use a pointer if the method changes the value, if the struct is big, or if it holds a `sync.Mutex`. If one method needs a pointer, give them all one. When unsure: pointer.

**Traps**

- `for _, u := range users { u.Age++ }` changes copies. Write `users[i].Age++`.
- `users["ada"].Age++` on a map of structs doesn't compile, because a map hands you a copy. Read it, change it, store it back.
- Copying a struct that holds a mutex copies the lock. `go vet` catches it.

**There is no inheritance.** Putting a type inside a struct without a name (embedding) lends you its methods. That is delegation: the inner type doesn't know about the outer one.

**In conversation:** "Pointers here are about sharing and mutation first, and about speed second."

## Slices and maps {#slices-maps}
keys: array, append, copy, len, cap, slice of slice, aliasing, map order, comma ok, delete, clone, sort, contains, filter
see: go/zero-values, go/structs, cs/choosing
docs: Go slices: usage and internals https://go.dev/blog/slices-intro
docs: Package slices https://pkg.go.dev/slices
docs: Package maps https://pkg.go.dev/maps

A slice is a small header (pointer, length, capacity) that looks at an array. Copying the header does not copy the data.

```go
//# func demo(ages map[string]int) {
a := []int{1, 2, 3, 4}
b := a[:2]           // same array underneath
b = append(b, 99)    // had room, so it wrote over a[2]
fmt.Println(a)       // [1 2 99 4]
c := slices.Clone(a) // an independent copy

age, ok := ages["ada"] // ok tells "missing" from "zero"
//# _, _, _ = c, age, ok
//# }
```

- **Always keep the result:** `s = append(s, x)`. It may have moved to a bigger array.
- **Handing out an inner slice hands out write access.** Return `slices.Clone(s.items)` from a type that guards its data.
- **A small slice of a huge array keeps all of it in memory.** Clone the part you keep.
- **Map order is random on purpose.** Sort the keys before showing them: `slices.Sorted(maps.Keys(m))`.
- **Maps are not safe for concurrent use.** Two goroutines, one writing: a crash you can't recover from.
- Know the size? `make([]T, 0, n)` avoids regrowing. `make([]T, n)` gives you n zero items, and appending then starts **after** them. That mix-up is a classic.

Before writing a loop, look in `slices` and `maps`: `Contains`, `Index`, `SortFunc`, `Equal`, `Collect`.

# Errors and types

## Errors as values {#errors}
keys: try catch, exception, throw, err nil, wrap, errors.Is, errors.As, AsType, sentinel, %w, fmt.Errorf, handle error, ignored error
see: go/panic, api/errors, craft/failure
docs: Working with errors in Go 1.13 https://go.dev/blog/go1.13-errors
docs: Package errors https://pkg.go.dev/errors

An error is an ordinary return value. The caller sees it in the signature and decides.

```go
var ErrNotFound = errors.New("user not found") // a sentinel callers can compare

func load(id string) error {
	if id == "" {
		return fmt.Errorf("load %q: %w", id, ErrNotFound) // %w keeps the original inside
	}
	return nil
}

func handle(id string) string {
	err := load(id)
	if errors.Is(err, ErrNotFound) { // looks through every wrapper
		return "404"
	}
	if err != nil {
		return "500"
	}
	return "200"
}
```

- **`errors.Is`** asks "is this that error?". **`errors.As`** asks "is there an error of this *type*, so I can read its fields?". Go 1.26 added the shorter `errors.AsType[T](err)`.
- **Never compare with `==` or by text.** Wrapping breaks both.
- **Add what the caller doesn't know.** `open config: permission denied` beats `error occurred`. Lowercase, no full stop, because errors get chained.
- **Handle an error once.** Log it *or* return it. Doing both prints the same failure five times.
- `%w` makes the inner error part of your public promise. Use `%v` when callers shouldn't depend on it.

**Off the record.** `if err != nil` feels noisy for about two weeks. Then you notice you always know where a function can fail. Don't build a clever helper to hide it; reviewers will ask you to take it out.

## Panic, defer and recover {#panic}
keys: crash, throw, finally, cleanup, defer order, recover, stack trace, must, close file
see: go/errors, go/goroutines
docs: Defer, Panic, and Recover https://go.dev/blog/defer-panic-and-recover

`defer` runs a call when the function returns, however it returns. It is Go's `finally`.

```go
func read(path string) ([]byte, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close() // after the err check: f is only valid now
	return io.ReadAll(f)
}
```

- Deferred calls run last-in, first-out. Their arguments are evaluated **now**, not later.
- `defer` waits for the **function**, not the loop body. A thousand files opened in one loop stay open until the end. Move the body into its own function.
- When writing, the error from `Close` matters: it can be where a full disk shows up.

**Panic is for bugs, not for bad input.** An index out of range is a bug. A missing file is an error.

A panic in **any** goroutine ends the whole program, and only a deferred function in *that* goroutine can `recover` it. `net/http` recovers its handlers for you. The goroutines you start yourself are on their own.

Names that start with `Must` (`regexp.MustCompile`) panic on failure. Use them for values fixed at start-up, never on user input.

## Interfaces {#interfaces}
keys: implements, duck typing, any, type assertion, type switch, nil interface, mock, dependency injection, accept interfaces return structs, does not implement
see: go/structs, go/testing, craft/abstraction
docs: Effective Go: Interfaces https://go.dev/doc/effective_go#interfaces
docs: Why is my nil error not nil? https://go.dev/doc/faq#nil_error

A type satisfies an interface by having its methods. Nobody writes `implements`.

```go
type Store interface { // defined by the code that USES it
	Get(id string) (string, error)
}

type memory map[string]string

func (m memory) Get(id string) (string, error) { return m[id], nil }

var _ Store = memory{} // a compile-time check, at no cost

func show(v any) string {
	switch x := v.(type) { // type switch
	case string:
		return x
	case fmt.Stringer:
		return x.String()
	}
	return "?"
}
```

- **Keep them small.** One or two methods. `io.Reader` has one, and half of Go is built on it.
- **Accept interfaces, return structs.** The caller picks what to pass in and gets something concrete back.
- **Define them where they're used**, and only once you need a second implementation or a fake for a test. An interface with one implementation is a detour for the reader.

**The famous trap.** An interface holds a type *and* a value. A nil `*MyErr` stored in an `error` gives an interface that is **not** nil, because the type is set. So never declare `var e *MyErr` and `return e`. Return a plain `nil`.

**`does not implement (method has pointer receiver)`** You passed `T`, and the methods are on `*T`. Pass `&v`.

## Generics, when they earn it {#generics}
keys: type parameter, comparable, constraint, any, generic function, generic method, T
see: go/interfaces, craft/abstraction
docs: When to use generics https://go.dev/blog/when-generics
docs: Go 1.27 release notes https://go.dev/doc/go1.27

```go
func Map[T, U any](in []T, f func(T) U) []U {
	out := make([]U, 0, len(in))
	for _, v := range in {
		out = append(out, f(v))
	}
	return out
}

type Set[T comparable] map[T]struct{} // comparable: usable with == and as a map key
```

Use them for containers and for helpers that work on a slice or map of any element. If the body only calls a method on `T`, you want an interface instead.

Since Go 1.27 a method can have its own type parameters. Older code uses plain functions for that, so you'll see both. Interface methods still can't.

**What experienced people do.** Write it twice with real types first. The third copy shows you what really varies. A plain `for` loop is good Go, and a chain of `Map(Filter(...))` usually isn't.

# Concurrency

## Goroutines {#goroutines}
keys: async await, promise, thread, go keyword, waitgroup, errgroup, goroutine leak, parallel, promise.all, background task, concurrent
see: go/channels, go/context, go/mutex, cs/concurrency
docs: Tour: Concurrency https://go.dev/tour/concurrency/1
docs: Package sync https://pkg.go.dev/sync

`go f()` runs `f` at the same time as you. It returns nothing: no promise, no result, no error.

```go
func fetchAll(urls []string, fetch func(string)) {
	var wg sync.WaitGroup
	for _, u := range urls {
		wg.Go(func() { fetch(u) }) // Go 1.25: Add, go and Done in one
	}
	wg.Wait() // Promise.all, without results
}
```

Older code writes `wg.Add(1)` **before** `go func()`, with `defer wg.Done()` inside. Calling `Add` inside the goroutine is a bug, because `Wait` may run first.

**Three questions for every `go` you write**

1. **How does it end?** If you can't point at the line, it's a leak. It stays forever, holding its memory.
2. **Who hears about its error?** `golang.org/x/sync/errgroup` collects the first one and cancels the rest.
3. **How many can there be?** One per request is fine. One per row of an unbounded list needs a limit.

**Good to know**

- When `main` returns, everything stops at once. Nothing waits for you.
- Since Go 1.22 each loop turn has its own variable. Older code says `u := u` to get that. You may delete it once `go.mod` says 1.22 or later.
- Goroutines are cheap (a few KB). What they *hold* isn't: connections, buffers, file handles.

**In conversation:** "Never start a goroutine without knowing how it will stop."

## Channels {#channels}
keys: chan, send, receive, buffered, unbuffered, close, range channel, deadlock, all goroutines are asleep, arrow, queue, backpressure, len channel
see: go/select, go/goroutines, go/mutex, cs/queues
docs: Spec: Channel types https://go.dev/ref/spec#Channel_types
docs: Effective Go: Channels https://go.dev/doc/effective_go#channels

A channel is a typed queue between goroutines. The arrow shows which way the data goes.

```go
//# func demo() {
jobs := make(chan string, 2) // room for 2; without a number: 0
jobs <- "a"                  // send; waits if there is no room
jobs <- "b"
fmt.Println(len(jobs), cap(jobs)) // 2 2
j := <-jobs                  // receive; waits if empty
close(jobs)                  // "no more values"
for rest := range jobs {     // reads until closed and empty
	fmt.Println(j, rest)
}
//# }
```

- **Unbuffered** means hand to hand: the sender waits for a receiver. **Buffered** means the sender only waits when it is full.
- **Only the sender closes**, and only if receivers need to know it's over. Sending on a closed channel panics. So does closing twice.
- Receiving from a closed channel returns the zero value at once. `v, ok := <-ch` tells you which it was.
- In a signature `chan<- T` can only send and `<-chan T` can only receive. Use them: the compiler then checks who does what.
- `all goroutines are asleep - deadlock!` Everybody is waiting. Usually it's a send with nobody receiving, or a `range` over a channel nobody closes.

**Choosing a buffer size.** 0 or 1 is easy to reason about. Any other number needs a reason you can say aloud: "eight workers, so eight slots". A bigger buffer doesn't fix a slow consumer. It hides it until later.

## select: wait for whichever comes first {#select}
keys: non-blocking send, default, try enqueue, promise.race, timeout, multiple channels, stand-in names, backpressure
see: go/switch-select, go/channels, go/context
docs: Spec: Select statements https://go.dev/ref/spec#Select_statements
docs: Go by Example: Select https://gobyexample.com/select

`select` waits on several channel operations and runs the first one that can go ahead. If several can, it picks one at random.

```go
type Inbox struct{ letters chan string }

// Wait until there is room, or until the caller gives up.
func (b *Inbox) Put(ctx context.Context, letter string) error {
	select {
	case b.letters <- letter:
		return nil
	case <-ctx.Done():
		return ctx.Err()
	}
}
```

**Add `default` and it never waits.** If no case is ready this instant, `default` runs. That turns "wait for room" into "is there room right now?":

```go
//# func demo(seats chan struct{}) string {
select {
case seats <- struct{}{}: // there was a free seat
	return "seated"
default: // no free seat: don't wait
	return "full"
}
//# }
```

- Examples use stand-in names. Look at **your** struct: what is the channel's field called, and what is the parameter called?
- `default` inside a `for` loop spins and burns a whole CPU core. In a loop you nearly always want to wait.
- A nil channel is never ready. Setting a channel variable to nil switches its case off.
- When two cases are ready the choice is random. If "stop" must win, check it first on its own.

## Context: deadlines and cancelling {#context}
keys: abortcontroller, abortsignal, timeout, cancel, ctx.Done, WithTimeout, deadline exceeded, context canceled, WithTimeoutCause, request scoped
see: go/select, go/goroutines, net/timeouts
docs: Package context https://pkg.go.dev/context
docs: Go Concurrency Patterns: Context https://go.dev/blog/context

A `context.Context` carries "stop now" down through a call chain. It's Go's `AbortSignal`.

```go
func slow(ctx context.Context) error {
	ctx, cancel := context.WithTimeout(ctx, 2*time.Second)
	defer cancel() // always, even on success: it frees the timer

	select {
	case <-time.After(5 * time.Second): // the "work"
		return nil
	case <-ctx.Done():
		return fmt.Errorf("slow: %w", ctx.Err()) // Canceled or DeadlineExceeded
	}
}
```

- **First parameter, named `ctx`.** Don't store it in a struct.
- **It's a request, not a kill switch.** Code that never looks at `ctx` never stops. A CPU loop has to check `ctx.Err()` now and then.
- A child can only be **shorter** than its parent. A 10 s timeout inside a 2 s request is 2 s.
- `context.Cause(ctx)` tells you *why* it ended, if someone gave a cause. That's how you tell "my own timer" from "the caller hung up".
- In an HTTP handler use `r.Context()`: it ends when the client goes away. For work that must outlive the request, start from `context.WithoutCancel(ctx)` and give it its own timeout.
- `context.WithValue` is for things like a trace id. If the function can't work without it, make it a parameter.

## Mutexes, atomics and data races {#mutex}
keys: lock, sync.Mutex, race detector, -race, RWMutex, atomic, concurrent map writes, data race, critical section, deadlock, singleflight
see: go/goroutines, go/channels, cs/concurrency
docs: Data Race Detector https://go.dev/doc/articles/race_detector
docs: The Go Memory Model https://go.dev/ref/mem

A data race is two goroutines touching the same memory, at least one of them writing, with nothing to order them. The result is not "an old value". It is undefined.

```go
type Hits struct {
	mu sync.Mutex // guards n; keep it right above what it guards
	n  map[string]int
}

func (h *Hits) Add(k string) {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.n == nil {
		h.n = make(map[string]int)
	}
	h.n[k]++
}
```

- **Run tests with `-race`.** It only sees races that really happen in that run, so your tests need real concurrency.
- **Don't hold a lock while doing I/O** or calling code you don't control. Copy what you need, unlock, then do the slow part.
- **"Check, then act" needs one lock around both.** Two safe calls in a row are not one safe operation.
- Go's locks aren't re-entrant. A locked method that calls another locking method waits for itself forever.
- `sync.RWMutex` is slower than `Mutex` unless reads are many and long. Measure before switching.
- For one counter: `var n atomic.Int64; n.Add(1)`.

**Channel or mutex?** Passing a value on to someone: channel. Protecting a value that stays put: mutex. "Share memory by communicating" is good advice, not a law. A mutex around a map is perfectly good Go.

# Everyday Go

## Testing {#testing}
keys: go test, table driven, t.Run, subtests, t.Fatal, t.Errorf, httptest, synctest, benchmark, coverage, golden file, fuzz, fake clock, -run, -count
see: go/interfaces, craft/testing, go/toolchain
docs: Package testing https://pkg.go.dev/testing
docs: Package testing/synctest https://pkg.go.dev/testing/synctest

A test is `func TestXxx(t *testing.T)` in a `_test.go` file. There's no assertion library in the box, and most teams manage without.

```go
//# func Slug(s string) string { return strings.ToLower(s) }
func TestSlug(t *testing.T) {
	tests := []struct{ name, in, want string }{
		{"simple", "Hello", "hello"},
		{"empty", "", ""},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			if got := Slug(tt.in); got != tt.want {
				t.Errorf("Slug(%q) = %q, want %q", tt.in, got, tt.want)
			}
		})
	}
}
```

- `t.Errorf` notes a failure and goes on. `t.Fatalf` stops this test. Say **got, then want**, with the input.
- `go test -run 'TestSlug/empty' ./...` runs one case. `-count=1` skips the cache. `-v` shows everything.
- `t.TempDir()`, `t.Context()` and `t.Cleanup()` tidy up after themselves.
- **Time and goroutines:** `synctest.Test` (Go 1.25) runs a test with a fake clock that jumps forward when everyone is waiting. No more `time.Sleep(100ms)` and hope.
- `net/http/httptest` starts a real server in one line. Prefer that to a mocked client.

**What experienced people do.** They see a new test fail once before they trust it. A test that never failed might be testing nothing.

## Modules, packages and layout {#modules}
keys: go.mod, go.sum, go get, go mod tidy, import, npm install, package.json, internal, project structure, cmd, dependency, replace, version, vendor, undefined package, import cycle
see: go/toolchain, craft/dependencies, tools/packages
docs: Organizing a Go module https://go.dev/doc/modules/layout
docs: Managing dependencies https://go.dev/doc/modules/managing-dependencies

`go.mod` names your module and its dependencies. `go.sum` holds their checksums. Commit both.

```sh
go mod init example.com/toolserver   # start
go get golang.org/x/sync@v0.10.0     # add one dependency, at a version you choose
go mod tidy                          # add what's missing, drop what's unused
go mod why -m golang.org/x/sync      # why is this here?
```

Start flat. Add folders when they earn it:

```text
toolserver/
  go.mod
  cmd/toolserver/main.go   small: read config, wire things, run
  queue/queue.go           package queue; tests sit beside it
  internal/auth/           nobody outside this module can import it
```

- A **package is a folder**, and its files see each other without imports.
- **Name packages after what they provide**: `queue`, `auth`. Not `utils`, `common` or `models`. The name is part of every call: `queue.New`, not `queue.NewQueue`.
- **Import cycles don't compile.** It usually means a type sits in the wrong place, or two packages are really one.
- You'll meet a popular "standard layout" repo with `pkg/` and a dozen folders. It isn't official. The page linked below is.
- `go get` runs no install scripts. That removes a whole class of attack npm has. The code still runs once you build it, so read what you add.

## The Go toolchain {#toolchain}
keys: gofmt, go vet, go fix, golangci-lint, staticcheck, govulncheck, go build, go run, gopls, pprof, delve, dlv, debugger, profile, go doc, build tags, cross compile
see: go/testing, tools/debugging, cs/performance
docs: Command go https://pkg.go.dev/cmd/go
docs: Diagnostics https://go.dev/doc/diagnostics

```sh
go run ./cmd/toolserver       # compile and run
go build -o bin/app ./cmd/app # one static file you can copy to a server
go vet ./...                  # likely bugs; run it always
go test -race ./...           # tests with the race detector
gofmt -w .                    # format; your editor should do this on save
go fix ./...                  # rewrite old idioms to modern ones (Go 1.26+)
go doc context.WithTimeout    # documentation, offline, in the terminal
govulncheck ./...             # known holes in code you really call (separate install)
```

- `./...` means "this folder and everything below it".
- **`go doc` is faster than a browser.** Try `go doc -src strings.Cut` to read the real code. The standard library is the best Go style guide there is.
- **Cross-compiling is two variables:** `GOOS=linux GOARCH=arm64 go build`.
- **Something is slow?** `go test -bench . -cpuprofile cpu.out`, then `go tool pprof -http=: cpu.out`. Look at the widest box first.
- **Something hangs?** Press Ctrl-\ in the terminal. Go prints what every goroutine is waiting for. That trick alone will make you look senior.

## HTTP servers and clients {#http}
keys: net/http, server, handler, middleware, mux, router, express, fetch, http client, timeout, body close, graceful shutdown, ListenAndServe, slog, HandleFunc
see: net/http, net/timeouts, go/context, api/rest
docs: Package net/http https://pkg.go.dev/net/http
docs: Routing enhancements https://go.dev/blog/routing-enhancements

The standard library is enough for most services.

```go
func serve(ctx context.Context) error {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /users/{id}", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		json.NewEncoder(w).Encode(map[string]string{"id": r.PathValue("id")})
	})
	srv := &http.Server{
		Addr: "127.0.0.1:8080", Handler: mux,
		ReadHeaderTimeout: 5 * time.Second, // the default is "no limit"
	}
	go func() {
		<-ctx.Done() // from signal.NotifyContext: Ctrl-C or SIGTERM
		grace, cancel := context.WithTimeout(context.Background(), 10*time.Second)
		defer cancel()
		srv.Shutdown(grace) // stop accepting, let running requests finish
	}()
	return srv.ListenAndServe()
}
```

- **`http.DefaultClient` has no timeout.** One stuck server and your goroutines pile up. Make one client with a `Timeout` and reuse it.
- **Always `defer resp.Body.Close()`** after the error check, and read the body to the end. Otherwise the connection can't be reused.
- **A 500 is not an `err`.** `err` means "no answer". Check `resp.StatusCode` too.
- **Return after `http.Error`.** It doesn't stop your handler.
- Limit what you read: `http.MaxBytesReader(w, r.Body, 1<<20)`.
- `ListenAndServe` returns the moment `Shutdown` *starts*. `main` has to wait for `Shutdown` to finish, or running requests die anyway.

## JSON and struct tags {#json}
keys: json.Marshal, Unmarshal, Decoder, omitempty, omitzero, tags, unknown fields, null, private field missing, parse json, encode
see: go/zero-values, api/rest, craft/security
docs: JSON and Go https://go.dev/blog/json
docs: Package encoding/json https://pkg.go.dev/encoding/json

```go
type Job struct {
	ID    string    `json:"id"`
	Tries int       `json:"tries,omitempty"` // left out when 0
	Due   time.Time `json:"due,omitzero"`    // Go 1.24: works for time.Time too
	note  string    // lowercase: JSON never sees it
}

func parse(r io.Reader) (Job, error) {
	var j Job
	dec := json.NewDecoder(io.LimitReader(r, 1<<20))
	dec.DisallowUnknownFields() // catch typos in input you control
	err := dec.Decode(&j)       // the & matters
	return j, err
}
```

- **A field that stays empty** is nearly always lowercase, or its tag has a typo.
- A missing field and a `0` look the same afterwards. If the difference matters, use `*int`.
- A nil slice encodes as `null`, an empty one as `[]`. Front ends care. Send `[]`.
- Numbers decoded into `any` become `float64`, so big ids lose digits. Decode into real types.
- `Decode` stops after the first value. Trailing junk goes unnoticed unless you look.

# Taste

## How Go people think {#idioms}
keys: idiomatic, proverbs, style, best practice, simplicity, naming, short names, clear is better than clever, conventions, community
see: craft/abstraction, craft/naming, go/interfaces
docs: Go Code Review Comments https://go.dev/wiki/CodeReviewComments
docs: Go Proverbs https://go-proverbs.github.io/

Go was made for big teams that read far more code than they write. Most of its culture follows from that.

- **Boring is a compliment.** Code should be obvious to a tired stranger. If a trick needs a comment, drop the trick.
- **Keep the happy path on the left.** Handle the error, return early, carry on. Deep nesting is a smell.
- **A little copying is better than a little dependency.** Ten copied lines are cheaper than a package you must watch forever.
- **Short names in small scopes.** `i`, `r`, `ctx` for a few lines. Longer names the further they travel.
- **The standard library first.** `net/http`, `slog`, `database/sql` and `testing` cover most services. Frameworks have to argue their way in.
- **Make dependencies visible.** Pass them to a constructor. Globals and `init()` make tests miserable.

**Where practice bends the rules**

- Some teams use `testify` for assertions, and that's fine. Follow the repo you're in.
- `panic` at start-up for bad configuration is normal, whatever the rule says. Nothing is running yet.
- One 800-line file is often easier to work with than twelve small ones.

**In conversation:** "I'd start with the standard library and one binary, and split when there's a reason I can name."
