# OS & command line

> What really happens under your program: processes, files, memory and signals.

# Programs

## Processes and signals {#processes}
keys: pid, kill, SIGTERM, SIGKILL, SIGINT, ctrl-c, daemon, zombie, background, fork, exit code, graceful shutdown, parent process, nohup
see: os/threads, os/descriptors, craft/shipping, tools/pipes
docs: signal(7) manual page https://man7.org/linux/man-pages/man7/signal.7.html

A process is a running program with its own memory, open files, environment and a number (pid). It can't see another process's memory.

```sh
sleep 60 &            # in the background
jobs; fg              # list them; bring one back
kill 1234             # SIGTERM: please stop
kill -9 1234          # SIGKILL: the kernel ends it, no goodbye
pgrep -fl toolserver  # find by name
```

- **SIGTERM asks.** Your program can finish its work, save and exit. Docker, systemd and Kubernetes send it first, then SIGKILL after a grace period (10 s in Docker, 30 s in Kubernetes).
- **SIGKILL can't be caught.** No cleanup, no `defer`. Your data has to survive it anyway, because a power cut is the same thing.
- **SIGINT** is Ctrl-C. Handle it like SIGTERM.
- Exit code above 128 means "ended by signal N-128". 137 is SIGKILL, and on a server that's usually the memory limit.
- A **zombie** has ended, but its parent hasn't asked how it went. It costs nearly nothing. Many of them mean a buggy parent.

**In conversation:** "On SIGTERM it stops accepting, drains what's in flight, and exits before the deadline. And it's safe if it never gets the chance."

## Threads, cores and the scheduler {#threads}
keys: thread, cpu bound, io bound, context switch, parallelism, concurrency, core, event loop, thread pool, blocking, async
see: cs/concurrency, go/goroutines, ts/async, rust/async
docs: Go: Concurrency is not parallelism https://go.dev/blog/waza-talk

Threads share one process's memory. The kernel decides who runs, and can switch at any moment, including halfway through your `count++`.

- **CPU-bound** work (hashing, parsing, images) is limited by cores. More threads than cores won't help.
- **I/O-bound** work (network, disk, database) is mostly waiting. Hundreds of tasks can share one core.

Say which one you have before you pick a tool. Most web services are I/O-bound.

- **Go** spreads many goroutines over a few threads, and does the waiting for you.
- **JavaScript** runs your code on one thread. Waiting is cheap, computing blocks everyone.
- **Rust** gives you real threads, or async with a runtime you choose.
- **Python** has a global lock in its usual build, so threads help with waiting, not with computing.

**Concurrency** is dealing with many things at once. **Parallelism** is doing many things at once. One cook with four pans, or four cooks.

## Memory: stack, heap and leaks {#memory}
keys: stack, heap, garbage collector, GC, leak, out of memory, OOM, virtual memory, rss, swap, cache line, stack overflow, allocation, escape analysis
see: cs/performance, rust/ownership, os/processes
docs: A Guide to the Go Garbage Collector https://go.dev/doc/gc-guide

- **Stack:** each call's local variables. Freed on return, nearly free to use, limited in size. Endless recursion ends in a stack overflow.
- **Heap:** everything that outlives its function. Someone has to free it: a garbage collector (Go, JavaScript) or the owner (Rust).

**You can leak memory with a garbage collector.** It frees what nothing points at. So a leak is something you forgot you still hold: a map that only grows, a listener never removed, a goroutine that never ends, a cache without a limit.

**How to spot one:** memory climbs in steps and never comes back to the same floor. Take two heap snapshots a few minutes apart and compare them.

- **Virtual size** is what was promised, **RSS** is what's really in use. Watch RSS.
- Linux often says yes to every allocation and kills a process later. You see exit code 137 and nothing in your own log.
- **Close memory is fast memory.** An array beats a linked list for nearly everything, because the CPU reads neighbours in advance.

**Every cache needs a limit.** It's the shortest useful sentence in this whole shelf.

# Files

## File descriptors: everything is a file {#descriptors}
keys: fd, stdin, stdout, stderr, socket, pipe, too many open files, EMFILE, ulimit, broken pipe, EPIPE, buffer, flush, unix socket
see: tools/pipes, os/files, net/ports
docs: pipe(7) manual page https://man7.org/linux/man-pages/man7/pipe.7.html

The kernel gives your program a small number for each open thing: file, network connection, pipe, terminal. 0 is input, 1 output, 2 errors. Reading and writing look the same for all of them, which is why pipes work with everything.

- **`too many open files`** is a leak nine times out of ten. Something isn't being closed: a response body, a file in a loop. Raising the limit only delays it. `lsof -p PID` shows what's open.
- **`broken pipe`** means the other side went away. For a server that's a normal Tuesday, not an error to page someone about.
- **Output is often buffered.** Going to a terminal it appears line by line. Into a pipe or a file it arrives in blocks. That's why your log looks empty until the program ends.
- **`read` may give you less than you asked for.** TCP is a stream with no message borders. Loop until you have it all, or use a helper such as `io.ReadFull`.
- Logs and progress go to **stderr**, results to **stdout**. Then people can pipe your tool.

## Files, paths and links {#files}
keys: inode, symlink, hard link, absolute path, relative path, rename, atomic write, temp file, directory, hidden file, path traversal, mount, file watcher
see: os/durability, os/permissions, craft/security
docs: rename(2) manual page https://man7.org/linux/man-pages/man2/rename.2.html

A file is data plus an **inode** (owner, size, times). A directory maps names to inodes. So a file can have two names, or none while someone still has it open.

- **Deleting an open file** removes the name. The space comes back when the last program closes it. That's the answer to "I deleted the huge log and the disk is still full".
- **`rename` within one disk is atomic.** Readers see the old file or the new one, never half. So write to `config.tmp`, then rename it over `config`. Between two disks it's a copy, and not atomic.
- **Editors save this way too**, which is why file watchers report odd names and "delete" events.
- **Relative paths** start at the *current directory*, not at your program's folder. That's why it works in your terminal and fails as a service.
- **Never glue user input into a path.** `../../etc/passwd` walks right out. In Go use `os.OpenRoot`. Elsewhere resolve the full path first, then check that it's still inside.
- macOS usually ignores upper and lower case in names, Linux doesn't. `import "./User"` works on your Mac and fails in CI.

## Permissions and users {#permissions}
keys: chmod, chown, rwx, 755, 644, 600, sudo, root, permission denied, EACCES, executable, umask, least privilege, setuid
see: os/files, craft/security, tools/ssh
docs: chmod(1) manual page https://man7.org/linux/man-pages/man1/chmod.1.html

`-rw-r--r--` reads: owner, group, everyone else. Read is 4, write is 2, execute is 1. Add them up.

```sh
ls -l deploy.sh
chmod +x deploy.sh     # make it runnable
chmod 600 ~/.ssh/key   # only I can read and write
chmod 755 bin          # I can change it, others can use it
id                     # who am I, in which groups?
```

- On a **directory**, `x` means "may enter" and `w` means "may add and delete files in it", whoever owns those files.
- **`chmod 777` isn't a fix.** It hides the real question: which user runs this, and what does it need?
- `sudo` runs as root and leaves root-owned files behind. `sudo npm install` breaks the next ten commands.
- Services run as their own user with as little as possible. When one is broken into, that's the size of the damage.
- Ports below 1024 traditionally need root on Linux. Listen on 8080 and put a proxy in front.

## Durability: did it really reach the disk? {#durability}
keys: fsync, crash, power loss, write ahead log, WAL, torn write, page cache, atomic, corruption, checksum, sync, flush to disk
see: os/files, data/transactions, data/logs
docs: SQLite: Atomic commit https://sqlite.org/atomiccommit.html
docs: fsync(2) manual page https://man7.org/linux/man-pages/man2/fsync.2.html

`write` puts bytes in the kernel's memory. The disk gets them later. If your **program** crashes, they're safe. If the **machine** loses power, they may not be.

`fsync` waits until the data is on the disk. It's slow (often milliseconds), so you choose where it matters.

**The rules**

1. Write the data, `fsync`, and **only then** say "saved".
2. For a new or renamed file, `fsync` the **directory** too. The name is data as well.
3. A crash can cut the last write anywhere. Put a length and a checksum on each record, so a half-written one can be recognised.

**Torn or corrupt?** A bad *last* record is a crash: drop it and go on. A bad record *in the middle* should be impossible: stop and tell someone. Guessing there loses data quietly.

- macOS's plain `fsync` doesn't force the drive's own cache. It needs `F_FULLFSYNC`. Go's `File.Sync` does that for you.
- Batch it: one `fsync` for a hundred records costs about the same as for one. That's "group commit", and every database does it.
- Most of the time the right answer is "use SQLite or Postgres". They've already met every bug on this page.

# The environment

## Environment variables and PATH {#env}
keys: env, export, PATH, command not found, .env, dotenv, zshrc, zprofile, config, secrets, twelve factor, which, shell profile
see: tools/shell, craft/security, os/processes
docs: The Twelve-Factor App: Config https://12factor.net/config

Each process has a list of `NAME=value` strings, **copied** from its parent when it starts. A child can't change its parent's.

```sh
export PORT=8080           # this shell and its children
PORT=9090 ./app            # this one run only
echo "$PATH" | tr ':' '\n' # where programs are looked for, in order
which -a node              # every match, first one wins
```

- **`command not found`** means "not in any PATH folder". It may be installed and still not be found.
- Edited `~/.zshrc`? Open terminals don't notice. Run `source ~/.zshrc`, or open a new one.
- **Apps started from the Dock don't read `.zshrc`.** So a tool works in the terminal and is "missing" in the app.
- Everything in the environment is text. `DEBUG=false` is a non-empty string, and in many languages that's true.
- **Settings that differ between places go in the environment. Secrets too**, but they leak into crash reports, child processes and `ps`. Large teams use a secret manager.
- Read all of it once at start-up, check it, and fail loudly. Not at 3 a.m. on the first request that needs it.

## Text, encodings and line endings {#text}
keys: utf-8, unicode, ascii, emoji length, bom, crlf, newline, normalization, bytes vs characters, mojibake, base64, hex, collation
see: rust/strings, cs/numbers
docs: The Unicode Standard: UTF-8 FAQ https://www.unicode.org/faq/utf_bom.html

A file holds bytes. An encoding says which characters they mean. Use **UTF-8** everywhere.

- **"Length" has several answers.** For a family emoji: 25 bytes, 11 units in JavaScript, 7 code points, 1 thing on the screen. Decide which one your limit is about.
- **The same é can be stored in two ways**, and they don't compare as equal. Normalise (NFC) before you compare names or use them as keys.
- `cafÃ©` means UTF-8 was read as Latin-1. The data is usually fine and the reader is wrong.
- Windows ends lines with `\r\n`. If a script fails with `bad interpreter: ^M`, that's why.
- Upper and lower case depend on the language. In Turkish, `i` in capitals is `İ`. Compare ids byte by byte, not by lowercasing them.
- **Base64 isn't encryption.** It's a spelling. Anyone can read it.

## Time {#time}
keys: timezone, utc, unix timestamp, monotonic clock, daylight saving, date, iso 8601, duration, clock skew, ntp, midnight
see: net/timeouts, data/distributed, go/testing
docs: Go: Package time, monotonic clocks https://pkg.go.dev/time#hdr-Monotonic_Clocks
docs: RFC 3339 https://www.rfc-editor.org/rfc/rfc3339

- **Store moments in UTC. Show them in the reader's zone.**
- **The exception: future appointments.** "9:00 in Berlin next May" has to be stored as local time plus zone name, because governments change the rules.
- **Two clocks.** The wall clock can jump, even backwards. The monotonic clock only goes forward. Measure durations with the second one (`time.Since`, `performance.now()`, `Instant::now()`).
- **Machines disagree about the time.** Don't order events from two servers by their timestamps.
- A day isn't always 24 hours. "Tomorrow at the same time" is calendar arithmetic, not plus 86,400 seconds.
- Seconds or milliseconds? JavaScript uses milliseconds, Unix and tokens use seconds. A date in 1970, or the year 58,000, is this mistake.
- **Pass the clock in.** Code that calls `now()` deep inside can't be tested without waiting.
