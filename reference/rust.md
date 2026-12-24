# Rust

> The compiler is a strict colleague: it asks who owns what, before it can go wrong.

# First hour

## Rust in one page {#primer}
keys: syntax, basics, cheat sheet, let mut, fn, struct, impl, macro, println, expression, semicolon, getting started, cargo new
see: rust/ownership, rust/option-result, rust/enums
docs: The Rust Programming Language https://doc.rust-lang.org/book/
docs: Rust by Example https://doc.rust-lang.org/rust-by-example/

```rust
#[derive(Debug, Clone, PartialEq)] // ask for common abilities
struct Job {
    id: String,
    tries: u32,
}

impl Job {
    fn new(id: &str) -> Self { // no self: called as Job::new("a")
        Job { id: id.to_string(), tries: 0 }
    }
    fn retry(&mut self) -> u32 { // &mut self: may change it
        self.tries += 1;
        self.tries // no semicolon: this is the return value
    }
}

fn demo() {
    let mut job = Job::new("a"); // fixed unless you say mut
    job.retry();
    let label = if job.tries > 1 { "again" } else { "first" }; // if has a value
    println!("{label}: {job:?}"); // ! marks a macro
}
```

What surprises people:

- **The last expression is the result.** A stray `;` turns it into `()`, and you get `expected u32, found ()`.
- **`String` owns text, `&str` looks at text.** Take `&str` as a parameter, store `String` in a struct.
- **No null, no exceptions.** There is `Option` and `Result`, and you must open them.
- **Numbers never convert silently.** Write `u64::from(x)`, or `usize::try_from(x)?` when it might not fit.
- **Fight for a week, then coast.** The learning curve is steep at the start and pays you back later.

## Ownership and moves {#ownership}
keys: borrow of moved value, use of moved value, move, clone, copy, drop, owner, E0382, value used here after move, memory
see: rust/borrowing, rust/strings, rust/smart-pointers
docs: The Book: Ownership https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html
docs: Error E0382 https://doc.rust-lang.org/error_codes/E0382.html

Every value has one owner. When the owner goes out of scope, the value is freed. Assigning it, or passing it to a function, **moves** it.

```rust
//# fn demo() {
let a = String::from("log");
let b = a;            // moved: a can't be used any more
let c = b.clone();    // a second, independent String
let n = 5;
let m = n;            // numbers, bool and char are Copy: both still work
println!("{b} {c} {n} {m}");
//# }
```

**`borrow of moved value`: what to do**, in this order:

1. **Lend it instead.** Change the function to take `&T` or `&str`. This is right most of the time.
2. **Use it earlier.** Move the last use above the move.
3. **Clone it.** Small, or not in a hot loop? Clone and carry on. Experienced people do this all the time and tidy up later if a profiler asks.

**Why it's worth it.** The same rule that frees memory also closes files, releases locks and ends connections. When a `MutexGuard` or a `File` goes out of scope, it is done. You can't forget.

**In conversation:** "Ownership makes resource lifetimes part of the type, so whole classes of bugs don't compile."

## Borrowing {#borrowing}
keys: reference, ampersand, &mut, cannot borrow as mutable, already borrowed, E0502, E0499, E0596, borrow checker, slice
see: rust/ownership, rust/lifetimes, rust/collections
docs: The Book: References and borrowing https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html
docs: Error E0502 https://doc.rust-lang.org/error_codes/E0502.html

At any moment you may have **many readers (`&T`) or one writer (`&mut T`)**, never both.

```rust
//# fn demo() {
let mut log = vec![1, 2, 3];
let first = log[0];   // copies the number out: nothing stays borrowed
log.push(first);      // fine

let last = &log[log.len() - 1]; // a borrow starts...
println!("{last}");             // ...and ends at its last use
log.push(5);                    // fine again
//# }
```

Swap those last two lines and you get `cannot borrow as mutable because it is also borrowed as immutable`. That isn't pedantry: `push` may move the whole list to new memory, and `last` would point at nothing.

**Ways out**

- **Finish reading before you write.** Copy or clone the small thing you need.
- **Shorten the borrow** with an extra `{ }` block.
- **Borrow fields, not the whole.** `&mut self.index` and `&self.log` can live side by side. `self.helper()` borrows everything.
- **Keep an index or a key** instead of a reference. For graphs and trees this is the normal design, not a hack.
- **For a map**, use `entry`: one lookup, one borrow.

If you're fighting for more than ten minutes, the design is usually what's wrong: two parts both want to own the data.

## Option, Result and ? {#option-result}
keys: question mark operator, unwrap, expect, none, some, ok, err, null, error handling, map_err, ok_or, if let, let else, exceptions, called unwrap on a none value
see: rust/errors, rust/enums, rust/panics
docs: The Book: Recoverable errors https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html
docs: std::option https://doc.rust-lang.org/std/option/

`Option<T>` is "maybe a value". `Result<T, E>` is "a value or an error". `?` means "give me the value, or return the failure from this function".

```rust
fn port(line: &str) -> Result<u16, String> {
    let (_, raw) = line.split_once('=').ok_or("no '=' in line")?; // Option -> Result
    let n = raw.trim().parse::<u16>().map_err(|e| format!("bad port: {e}"))?;
    Ok(n)
}

fn show(name: Option<&str>) -> String {
    let Some(name) = name else { // let-else: leave early, keep the happy path flat
        return "nobody".into();
    };
    name.to_uppercase()
}
```

- `?` works only in a function that itself returns `Result` or `Option`. That's what `the ? operator can only be used in a function that returns...` says.
- **`unwrap()` crashes on failure.** Fine in tests and throw-away code. In real code use `?`, or `expect("why this can't fail")`.
- Handy: `unwrap_or(0)`, `unwrap_or_default()`, `ok_or(err)`, `.map(...)`, `.and_then(...)`, `is_some_and(...)`.
- An iterator of Results collects into one Result: `lines.map(parse).collect::<Result<Vec<_>, _>>()?`. It stops at the first error.

# Types that help

## Enums and match {#enums}
keys: pattern matching, union, variant, non-exhaustive patterns, E0004, match arms, state machine, matches, if let chains
see: rust/option-result, ts/unions, craft/modeling
docs: The Book: Enums https://doc.rust-lang.org/book/ch06-00-enums.html
docs: The Book: Patterns https://doc.rust-lang.org/book/ch19-00-patterns.html

An enum variant can carry data. `match` must cover every one.

```rust
enum Tail {
    Clean,
    Torn { at: usize },
    Corrupt(String),
}

fn report(t: &Tail) -> String {
    match t {
        Tail::Clean => "ok".into(),
        Tail::Torn { at } if *at == 0 => "empty".into(), // a guard
        Tail::Torn { at } => format!("cut at byte {at}"),
        Tail::Corrupt(why) => format!("stop: {why}"),
    }
}
```

- **`non-exhaustive patterns` is a gift.** Add a variant and the compiler lists every place to update. A `_ =>` arm switches that off, so avoid it on your own enums.
- **Make bad states impossible.** `struct Conn { connected: bool, socket: Option<Socket> }` allows nonsense. `enum Conn { Down, Up(Socket) }` doesn't.
- One case only: `if let Some(x) = y { ... }`. A yes/no answer: `matches!(t, Tail::Clean)`.

This is the feature Rust people miss most in other languages.

## Traits and generics {#traits}
keys: interface, impl trait, dyn, trait bound, where, trait object, E0277, the trait bound is not satisfied, blanket impl, generic, monomorphization, derive, orphan rule
see: rust/enums, go/interfaces, craft/abstraction
docs: The Book: Traits https://doc.rust-lang.org/book/ch10-02-traits.html
docs: Rust API Guidelines https://rust-lang.github.io/api-guidelines/

A trait is a set of methods a type can promise. A generic with a bound accepts any type that keeps the promise.

```rust
//# use std::io::{self, Write};
struct Log<W: Write> {
    out: W,
}

impl<W: Write> Log<W> {
    fn line(&mut self, s: &str) -> io::Result<()> {
        writeln!(self.out, "{s}")
    }
}

fn total(xs: impl Iterator<Item = u64>) -> u64 { // shorthand for a generic
    xs.sum()
}
//# fn demo() { let _ = Log { out: Vec::new() }.line("a"); total([1u64].into_iter()); }
```

Pass a `File` in production and a `Vec<u8>` in tests. That is dependency injection without a framework.

- **`impl Trait` / `<T: Trait>`**: the compiler makes a copy per type. Fast. The default choice.
- **`Box<dyn Trait>`**: one copy, chosen while running. Use it for a mixed list, or for plug-ins.
- **`the trait bound X: Y is not satisfied`**: your type doesn't keep a promise. Often a missing `#[derive(...)]`, or you passed `T` where `&T` was wanted.
- **The orphan rule:** you can't implement someone else's trait for someone else's type. Wrap it: `struct Mine(Theirs);`.
- Derive `Debug` on nearly everything. You'll want to print it at 2 a.m.

## Lifetimes, just enough {#lifetimes}
keys: tick a, 'a, 'static, missing lifetime specifier, E0106, does not live long enough, E0597, returns a reference to data owned by the current function, E0515
see: rust/borrowing, rust/smart-pointers
docs: The Book: Lifetimes https://doc.rust-lang.org/book/ch10-03-lifetime-syntax.html

A lifetime is a name for "how long this borrow is good for". You're **describing** it, not changing it.

```rust
// The result borrows from `log`, not from `key`.
fn find<'a>(log: &'a [String], key: &str) -> Option<&'a str> {
    log.iter().find(|l| l.starts_with(key)).map(String::as_str)
}
```

You write one only when the compiler can't guess, mostly when there are two inputs and it asks which one the result comes from.

**`returns a reference to data owned by the current function`** You made something here and tried to lend it out. It's freed when the function ends. Return the owned thing: `String`, not `&str`.

**Advice that saves days**

- **Don't put references in structs yet.** Own the data (`String`, `Vec`). Borrowing structs are for parsers and iterators.
- `T: 'static` doesn't mean "lives forever". It means "holds no short borrows". An owned `String` qualifies. Threads and `tokio::spawn` ask for it.
- If you're writing three lifetimes on one function, step back. Clone, use an index, or use `Arc`.

## Strings and bytes {#strings}
keys: str, String, to_string, utf-8, len bytes, chars, cannot index string, char boundary, format, as_bytes, OsString, path
see: rust/ownership, os/text, rust/collections
docs: The Book: Strings https://doc.rust-lang.org/book/ch08-02-strings.html
docs: Primitive type str https://doc.rust-lang.org/std/primitive.str.html

Text is always valid UTF-8, and `len()` counts **bytes**.

```rust
//# fn demo() {
let s = "naïve";
assert_eq!(s.len(), 6);            // ï takes two bytes
assert_eq!(s.chars().count(), 5);
assert_eq!(s.get(0..3), None);     // 3 is in the middle of ï: get says None
let owned: String = s.to_string(); // &str -> String
let back: &str = &owned;           // String -> &str, for free
let line = format!("{back}={}", 1);
//# let _ = line;
//# }
```

- `s[0]` doesn't exist, because "the first letter" isn't a simple question in Unicode.
- `&s[0..3]` **panics** in the middle of a character. Use `get(..)` on input you don't control.
- Not sure it's text? Keep `Vec<u8>` and convert at the edge: `String::from_utf8(bytes)?`.
- File names aren't always UTF-8. That's why `Path` and `OsStr` exist.
- Need "sometimes borrowed, sometimes owned"? That's `Cow<str>`. Not on day one.

## Collections and iterators {#collections}
keys: vec, hashmap, iter, map, filter, collect, into_iter, iter_mut, entry, sort, closure, lazy, btreemap, or_insert
see: rust/borrowing, cs/choosing, rust/option-result
docs: std::collections https://doc.rust-lang.org/std/collections/
docs: std::iter::Iterator https://doc.rust-lang.org/std/iter/trait.Iterator.html

```rust
//# use std::collections::HashMap;
fn count(words: &[&str]) -> Vec<(String, u32)> {
    let mut seen: HashMap<String, u32> = HashMap::new();
    for w in words {
        *seen.entry(w.to_string()).or_insert(0) += 1; // insert or update, one lookup
    }
    let mut out: Vec<_> = seen.into_iter().filter(|(_, n)| *n > 1).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}
```

Three ways to walk a list:

- `iter()` gives `&T`. The list is still yours.
- `iter_mut()` gives `&mut T`. You can change items in place.
- `into_iter()` gives `T`. The list is used up. `for x in list` does this.

- **Iterators are lazy.** Nothing happens until `collect`, `sum`, `for` or similar. `unused Map that must be used` is telling you that.
- `collect` needs to know the target: `collect::<Vec<_>>()`.
- `or_insert` **keeps** an existing value. `insert` **replaces** it. Mixing them up is a quiet bug.
- `HashMap` order is random. Use `BTreeMap` when you want sorted keys.
- A plain `for` loop is as fast and often clearer. Use whichever reads better.

# Real programs

## Error types {#errors}
keys: thiserror, anyhow, Box dyn Error, From, custom error, Display, error enum, context, source
see: rust/option-result, api/errors, go/errors
docs: std::error::Error https://doc.rust-lang.org/std/error/trait.Error.html
docs: The Book: To panic or not https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html

One variant per reason a caller might treat differently, with the data to explain it.

```rust
use std::fmt;

#[derive(Debug)]
enum LoadError {
    Io(std::io::Error),
    TooBig { len: u64, max: u64 },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "could not read: {e}"),
            LoadError::TooBig { len, max } => write!(f, "{len} bytes is over {max}"),
        }
    }
}
impl std::error::Error for LoadError {}

impl From<std::io::Error> for LoadError { // now ? converts by itself
    fn from(e: std::io::Error) -> Self {
        LoadError::Io(e)
    }
}
```

**The usual split**

- **A library** gives an enum, so callers can match. The `thiserror` crate writes the boilerplate above for you.
- **An application** mostly wants "what happened, with context". The `anyhow` crate does that: `.context("reading config")?`.
- `Box<dyn Error>` needs no crate and is fine for a small program.

Don't put every error in the program into one giant enum. Callers can't tell which can really happen.

## When to panic {#panics}
keys: unwrap, expect, index out of bounds, overflow, assert, unreachable, todo, backtrace, RUST_BACKTRACE, attempt to subtract with overflow
see: rust/option-result, rust/errors, cs/numbers
docs: The Book: To panic or not https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html

A panic says "this program has a bug". Bad input is not a bug.

```rust
fn header(buf: &[u8]) -> Option<u32> {
    let raw = buf.get(0..4)?;              // buf[0..4] would panic on short input
    Some(u32::from_le_bytes(raw.try_into().ok()?))
}

fn end(start: usize, len: usize) -> Option<usize> {
    start.checked_add(len) // a length from a file can be anything
}
```

- **Overflow panics in debug builds and wraps silently in release builds.** With numbers from outside, use `checked_`, `saturating_` or `wrapping_` and say which you mean.
- `usize` can't go below zero, so `list.len() - 1` on an empty list blows up.
- `RUST_BACKTRACE=1 cargo run` shows where it came from.
- `todo!()` compiles anywhere and panics when reached. Good for sketching a design top-down.
- `expect("config was checked at start-up")` states *why* it can't fail. The reader learns something, and so do you when it does.

## Sharing: Box, Rc, Arc, Mutex {#smart-pointers}
keys: smart pointer, reference counting, RefCell, interior mutability, Arc Mutex, already borrowed, Send, Sync, thread, spawn, channel, E0373, cannot be sent between threads safely
see: rust/ownership, rust/async, cs/concurrency
docs: The Book: Shared-state concurrency https://doc.rust-lang.org/book/ch16-03-shared-state.html
docs: std::sync https://doc.rust-lang.org/std/sync/

- `Box<T>`: one owner, on the heap. For recursive types and `dyn Trait`.
- `Rc<T>`: several owners, one thread. `Arc<T>`: several owners, many threads.
- `RefCell<T>` / `Mutex<T>`: change what's inside through a shared reference, checked while running.

```rust
//# use std::{sync::{Arc, Mutex}, thread};
//# fn demo() {
let hits = Arc::new(Mutex::new(0));
let workers: Vec<_> = (0..4)
    .map(|_| {
        let hits = Arc::clone(&hits); // a new handle, not a copy of the data
        thread::spawn(move || *hits.lock().unwrap() += 1)
    })
    .collect();
for w in workers {
    w.join().unwrap();
}
println!("{}", hits.lock().unwrap());
//# }
```

- **The data is inside the lock.** You can't forget to lock, because there's no other way in.
- The lock is held until the guard is dropped. Keep that short, and never across an `.await`.
- `lock().unwrap()` is normal. It only fails if another thread panicked while holding the lock.
- `Rc cannot be sent between threads safely`: use `Arc`. The compiler has just prevented a data race.
- `std::thread::scope` lets threads borrow local data, with no `Arc` at all.
- `Arc<Mutex<...>>` everywhere means the design is asking for one owner and a channel (`std::sync::mpsc`).

## Async Rust, honestly {#async}
keys: async await, tokio, future, spawn, block_on, async fn, executor, runtime, axum, join, select, Send, blocking
see: rust/smart-pointers, cs/concurrency, os/processes
docs: The Book: Async and await https://doc.rust-lang.org/book/ch17-00-async-await.html
docs: Tokio tutorial https://tokio.rs/tokio/tutorial

An `async fn` returns a future, and **a future does nothing until it's awaited or spawned**. That's unlike a JavaScript promise, which starts by itself. Rust ships no runtime, and most people use Tokio.

**Do you need it?** Thousands of connections that mostly wait: yes. A command-line tool, or a few parallel jobs: plain threads are simpler and just as fast.

**Traps**

- **Never block the runtime.** `std::thread::sleep`, heavy CPU work or a slow file read stops every task on that thread. Use `tokio::time::sleep` and `spawn_blocking`.
- **Dropping a future cancels it** at its last `.await`. `select!` drops the losers. Ask what is half-done at that point.
- `future cannot be sent between threads safely`: something that isn't `Send` (an `Rc`, a std `MutexGuard`) is alive across an `.await`. End its scope first.
- Async spreads: a function that awaits must be async, and so must its callers. Keep the core of your logic plain and async only at the edges.

## Cargo and the toolbox {#cargo}
keys: cargo, clippy, rustfmt, cargo test, cargo check, crates.io, features, workspace, edition, rust-analyzer, build.rs, cargo audit, release build, Cargo.lock, target folder size
see: rust/testing, craft/dependencies, tools/packages
docs: The Cargo Book https://doc.rust-lang.org/cargo/
docs: Clippy https://doc.rust-lang.org/clippy/usage.html

```sh
cargo check                    # type-check only: the fast loop
cargo test decode              # tests whose name contains "decode"
cargo clippy --all-targets -- -D warnings
cargo fmt
cargo run --release            # optimised; debug builds can be 10-100x slower
cargo add serde --features derive
cargo tree -i syn              # who pulled this in?
rustup doc --std               # offline docs in the browser
rustc --explain E0502          # a full page on one error
```

- **Clippy is a teacher.** Read what it says instead of silencing it.
- **Never measure speed in a debug build.**
- Commit `Cargo.lock`. Your build then gets the same versions as everyone's.
- `serde = "1.0"` means "1.0 or any later 1.x". Pin with `=` where that matters.
- **`build.rs` and proc macros run on your machine when you build.** They're Rust's version of a postinstall script. `cargo audit` checks known holes, and reading the tree is still your job.
- `target/` grows to many gigabytes. `cargo clean` is safe.

## Testing in Rust {#testing}
keys: cargo test, assert_eq, should_panic, cfg test, integration tests, doc test, proptest, mod tests, nocapture
see: rust/cargo, craft/testing
docs: The Book: Writing tests https://doc.rust-lang.org/book/ch11-01-writing-tests.html

```rust
fn double(n: u32) -> Option<u32> {
    n.checked_mul(2)
}

#[cfg(test)]
mod tests {
    use super::*; // sees private items too

    #[test]
    fn doubles_and_refuses_overflow() {
        assert_eq!(double(2), Some(4));
        assert_eq!(double(u32::MAX), None, "must not wrap");
    }
}
```

- Unit tests sit in the same file. Files in `tests/` see only the public API, as a user would.
- `cargo test name -- --nocapture` shows your `println!`.
- A test can return `Result`, so you can use `?` inside it.
- Tests run in parallel. Two that share a file or a port will fail now and then.
- Code in `///` comments runs as a test. Documentation that can't go stale.
- For parsers, "decode(encode(x)) == x for any x" finds more bugs than ten examples. The `proptest` crate does this.

# Taste

## How Rust people think {#idioms}
keys: idiomatic, zero cost, unsafe, make illegal states unrepresentable, newtype, parse don't validate, best practice, community, clone is fine
see: rust/enums, craft/modeling, craft/abstraction
docs: API Guidelines checklist https://rust-lang.github.io/api-guidelines/checklist.html
docs: Rust Design Patterns https://rust-unofficial.github.io/patterns/

- **Make the compiler carry the rule.** A `struct UserId(u64)` can't be passed where an `OrderId` belongs. It costs nothing at run time.
- **Parse at the edge, trust inside.** Turn raw input into a type that can only be valid, once.
- **Borrow in arguments, own in structs.** Take `&str`, `&[T]`, `impl AsRef<Path>`. Store `String`, `Vec`, `PathBuf`.
- **Let the types drive the design.** Sketch the enums and the function signatures, fill in `todo!()`, and get it to compile. Then write the bodies.

**Where practice bends the rules**

- **Cloning is fine.** Beginners contort code to avoid a clone nobody would ever notice.
- **Not everything must be generic.** `&Path` is easier to read than `P: AsRef<Path>`, and compiles faster.
- **`unsafe` is not forbidden, it's a contract.** Most people never need to write it. When you do, say in a `// SAFETY:` comment why it holds.
- "It compiles, so it works" is half true. The compiler has no opinion about your logic.

**In conversation:** "I'd use Rust where a crash or a data race is expensive, and Go where the team needs to move quickly." Being able to say when *not* to use it is what sounds senior.
