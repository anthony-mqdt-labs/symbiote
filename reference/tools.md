# Everyday tools

> The programs around the code. Fluency here is what people notice first when they watch you work.

# The terminal

## Moving around the shell {#shell}
keys: zsh, bash, terminal, cd, ls, history, ctrl-r, alias, tab completion, shortcuts, command line, beginner, man, glob, wildcard
see: tools/pipes, tools/search, os/env
docs: Zsh documentation https://zsh.sourceforge.io/Doc/Release/
docs: GNU Bash manual https://www.gnu.org/software/bash/manual/bash.html

```sh
cd -                     # back to where you were
mkdir -p a/b/c           # make the whole path
cp -R src dst; mv a b    # copy a folder; move or rename
ls -lah                  # sizes people can read, hidden files too
man git-rebase           # the manual; / searches, q quits
!!                       # the last command again (sudo !!)
```

**Keys worth learning today**

- **Ctrl-R** searches your history as you type. This one saves the most time.
- **Ctrl-A / Ctrl-E** jump to the start and end of the line. **Ctrl-W** deletes a word, **Ctrl-U** the line.
- **Ctrl-C** stops a program. **Ctrl-Z** pauses it, `fg` brings it back. **Ctrl-D** means "end of input".
- **Tab** completes. Twice shows the options.

**Traps**

- The shell expands `*` **before** the program starts. `rm *` never sees a star, only names.
- Quote your variables: `"$file"`. Without the quotes, a space in a name makes it two arguments.
- Single quotes are literal, double quotes expand `$`.
- `rm` has no bin to restore from. Run `ls` with the same pattern first.

**What experienced people do.** Anything typed for the third time becomes an alias, a script or a `Makefile` line.

## Pipes, redirects and exit codes {#pipes}
keys: stdin, stdout, stderr, 2>&1, dev null, exit status, pipefail, set -e, &&, ||, tee, xargs, redirect, $?, command substitution
see: os/descriptors, tools/text, tools/scripts
docs: Bash manual: Redirections https://www.gnu.org/software/bash/manual/html_node/Redirections.html

Small programs read text and write text. `|` joins them.

```sh
go test ./... 2>&1 | tee out.txt     # errors too; on screen and into a file
make build && ./app                  # run only if the build worked
grep -q TODO main.go || echo "clean" # run only if grep found nothing
./app > out.log 2> err.log           # results and errors apart
git ls-files | xargs wc -l           # turn lines into arguments
echo $?                              # exit code of the last command
```

- **0 means success, anything else is a failure.** Scripts, CI and `&&` all depend on it.
- `>` empties the file first. `>>` adds to it. `sort f > f` leaves you with an empty file.
- Order matters: `> file 2>&1` sends both to the file. `2>&1 > file` doesn't.
- **A pipe reports its last program only.** `go test | tee out` "succeeds" when the tests fail. `set -o pipefail` fixes that.
- 126: not executable. 127: not found. 130: stopped by Ctrl-C. 137: killed, very often for using too much memory.

## Finding things {#search}
keys: grep, ripgrep, rg, find, fd, fzf, where is, search code, locate, which, command not found, regex search
see: tools/text, craft/reading
docs: ripgrep guide https://github.com/BurntSushi/ripgrep/blob/master/GUIDE.md

```sh
rg 'ErrFull'                    # search the project; skips what .gitignore skips
rg -n -C3 'func.*Enqueue' -t go # line numbers, 3 lines around, Go files only
rg -l 'TODO'                    # only the file names
rg -F 'a.b(c)'                  # plain text, not a pattern
find . -name '*.log' -mtime +7  # by name and age
which -a go                     # which program runs, and which others hide behind it
```

- **Search for the text on the screen.** An error message or a button label is the quickest way into unknown code.
- Then search for the function's name to find who calls it.
- `rg` finding nothing where you expect something? The file may be ignored. Try `rg -uu`.
- In an editor, "go to definition" and "find references" understand the code. `rg` also sees comments, config and docs. Use both.

## Slicing text {#text}
keys: jq, awk, sed, cut, sort, uniq, wc, head, tail, json command line, logs, column, tr, diff
see: tools/pipes, os/text, craft/observability
docs: jq manual https://jqlang.org/manual/

```sh
sort access.log | uniq -c | sort -rn | head  # the most common lines
awk '{print $1}' access.log                  # first column
cut -d, -f2 data.csv                         # second field, comma separated
tail -f app.log | grep --line-buffered ERROR # follow a log live
sed -n '40,60p' main.go                      # lines 40 to 60
jq '.items[] | {id, name}' data.json         # reshape JSON
jq -r 'select(.level=="error") | .msg' app.jsonl
diff -u old new
```

- **`sort | uniq -c | sort -rn`** answers "what happens most?" about nearly anything. Learn it by heart.
- `uniq` only joins neighbours, which is why you sort first.
- `jq -r` prints plain text without quotes. `jq .` alone tidies JSON up.
- macOS and Linux differ: `sed -i '' 's/a/b/' f` on a Mac, `sed -i 's/a/b/' f` on Linux.
- Past about three stages, or once you need real logic, write a small program instead.

## Shell scripts that don't bite {#scripts}
keys: bash script, set -euo pipefail, shebang, chmod +x, arguments, shellcheck, trap, heredoc, permission denied, makefile, make, task runner
see: tools/pipes, os/permissions, os/env
docs: ShellCheck https://www.shellcheck.net/
docs: GNU make manual https://www.gnu.org/software/make/manual/make.html

```sh
#!/usr/bin/env bash
set -euo pipefail            # stop on errors, on unset names, inside pipes

root=$(cd "$(dirname "$0")/.." && pwd)
name=${1:?usage: deploy.sh NAME}   # fail with a message if missing
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT          # clean up however it ends

for f in "$root"/*.md; do
  echo "$name: $f"
done
```

- Quote every variable. `rm -rf "$dir/"` with an empty `$dir` deletes from `/`. `${dir:?}` refuses.
- Run `shellcheck` on every script. It knows more traps than you do.
- `Permission denied` when you run it: `chmod +x script.sh`.
- `set -e` has holes. It's ignored inside `if` and before `&&`. Check important steps yourself.
- A `Makefile` is a good menu for a project: `make test`, `make run`. Its lines must start with a **tab**.
- Over 100 lines, or needs an array of things? Use a real language.

# Git and teamwork

## Git: the model in your head {#git}
keys: commit, branch, staging, index, HEAD, status, add -p, log, switch, restore, checkout, version control, detached head, stash, gitignore
see: tools/git-undo, tools/git-team
docs: Pro Git https://git-scm.com/book/en/v2
docs: git switch https://git-scm.com/docs/git-switch

A commit is a **snapshot** of the whole project plus a pointer to the one before. A branch is just a **name** that points at a commit. `HEAD` is where you are now. That's nearly all of it.

```sh
git status                    # always look first
git diff                      # not staged yet;  git diff --staged: about to commit
git add -p                    # choose piece by piece: a free review of your own work
git commit -m "Reject empty ids"
git switch -c fix-ids         # new branch;  git switch main: go back
git log --oneline --graph --all
git blame -w file.go          # who last changed this line, and in which commit
```

- **Commit small and often.** One idea per commit. You can tidy up before others see it.
- **The message says why.** The diff already shows what.
- `Detached HEAD` isn't damage. You're standing on a commit without a branch name. `git switch -c name` keeps your work.
- A `.gitignore` line does nothing for a file Git already tracks. `git rm --cached file` first.
- **A secret you committed is a leaked secret**, even if the next commit deletes it. Replace the key first, then clean the history.

## Undoing things in Git {#git-undo}
keys: reset, revert, reflog, amend, lost commit, undo commit, restore file, clean, recover, force push, mistake, wrong branch
see: tools/git, tools/git-team
docs: git reflog https://git-scm.com/docs/git-reflog
docs: Pro Git: Reset demystified https://git-scm.com/book/en/v2/Git-Tools-Reset-Demystified

**If you committed it, you can almost certainly get it back.** So commit before anything scary.

```sh
git restore file.go           # drop unsaved-to-git edits (these are gone for good)
git restore --staged file.go  # unstage, keep the edits
git commit --amend            # fix the last commit (before you push)
git reset --soft HEAD~1       # undo the commit, keep the changes staged
git revert abc123             # a new commit that undoes one: safe when shared
git reflog                    # everywhere HEAD has been: find the "lost" commit
git switch -c rescue HEAD@{2} # and take it back
```

- **Shared history: `revert`. Your own: rewrite freely.** Changing commits others already have makes their next pull a mess.
- `git reset --hard` and `git clean -fd` delete work that was never committed. Git can't help you after that.
- Need to push a rewritten branch? `--force-with-lease` refuses if someone else pushed in between. Plain `--force` doesn't ask.
- Committed on the wrong branch: `git switch -c right-branch`, then move the old one back with `git branch -f main origin/main`.

## Branches, rebases and pull requests {#git-team}
keys: merge, rebase, conflict, pull request, PR, code review, squash, fetch, pull, upstream, cherry-pick, bisect, github, gh, trunk based, worktree
see: tools/git, craft/review, tools/ci
docs: Pro Git: Rebasing https://git-scm.com/book/en/v2/Git-Branching-Rebasing
docs: git bisect https://git-scm.com/docs/git-bisect

- **Merge** joins two lines of work and keeps both histories. **Rebase** replays your commits on top of the newer ones, for a straight line.
- The common habit: rebase **your own** branch on `main` to stay current, then merge or squash through a pull request.

```sh
git fetch origin                 # look without touching your work
git rebase origin/main           # my commits on top of theirs
git rebase --abort               # panic button: back to before
git bisect start HEAD v1.4       # find the commit that broke it, by halving
git bisect run go test ./...     # ...automatically
git worktree add ../fix main     # a second folder on another branch
```

**Conflicts.** Git shows both versions between `<<<<<<<` and `>>>>>>>`. Decide what the code *should* say, which may be neither of them. Then run the tests. A clean merge can still be a broken program.

**A pull request people like**

- **Small.** 200 lines get read. 2,000 lines get "looks good".
- Say what changed, why, and how you checked it. Point at the part you're least sure about.
- Read your own diff on the website before you ask anyone else to.
- Keep moving code apart from changing code. Two pull requests, or at least two commits.

## Continuous integration {#ci}
keys: github actions, pipeline, build, deploy, cd, workflow, flaky test, continuous delivery, yaml, runner, release, feature flag, rollback
see: craft/testing, tools/docker, craft/shipping
docs: GitHub Actions documentation https://docs.github.com/en/actions
docs: Secure use of Actions https://docs.github.com/en/actions/reference/security/secure-use

CI runs your checks on a clean machine for every push. It answers "does it work anywhere but on my laptop?"

- **Run the same commands as people do.** `make check` locally and in CI. No secret second recipe.
- **Fast feedback first:** format and lint, then unit tests, then the slow ones. Beyond ten minutes people stop waiting for it.
- **A red main branch stops everything else.** Fix it or revert it. Don't build on top of it.
- **A flaky test is worse than none.** It teaches everyone to press "re-run" without reading. Fix it or delete it.

**It holds the keys to production, so treat it like production**

- Pin third-party actions to a full commit hash, not to a tag. In 2025 `tj-actions/changed-files` had its tags moved to code that leaked secrets (CVE-2025-30066).
- Give the job token the least it needs: `permissions: contents: read`.
- Never run code from a stranger's pull request with secrets available (`pull_request_target` is the usual hole).

# Programs you'll meet at work

## curl: talk to any API {#curl}
keys: http request, post json, headers, api test, httpie, postman, verbose, status code, curl -v, localhost
see: net/http, api/rest, net/tls
docs: Everything curl https://everything.curl.dev/
docs: curl man page https://curl.se/docs/manpage.html

```sh
curl -i localhost:8080/healthz               # show the status and headers too
curl -sS -X POST localhost:8080/jobs \
  -H 'Content-Type: application/json' \
  -d '{"id":"a1"}' | jq .
curl -v https://example.com                  # everything: DNS, TLS, headers
curl -sS -o /dev/null -w '%{http_code} %{time_total}s\n' https://example.com
curl -fsSL https://example.com/file -o file  # fail on 4xx/5xx, follow redirects
curl -N localhost:8080/events                # don't buffer: watch a stream live
```

- **curl exits with 0 on a 404.** In scripts use `-f`.
- `Connection refused`: nothing listens on that port. A timeout: a firewall, or the wrong address. Two different problems.
- Your browser's network tab has "Copy as cURL". It's the quickest way to repeat a failing request.
- Keep tokens out of your shell history: `-H "Authorization: Bearer $TOKEN"`.
- `curl ... | sh` runs a stranger's code unread. Download it, read it, then run it.

## Docker and containers {#docker}
keys: container, image, dockerfile, compose, volume, port mapping, layer, multi-stage, registry, kubernetes, docker run, exec, logs, healthcheck, cannot connect localhost
see: os/processes, net/ports, tools/ci
docs: Docker: Building best practices https://docs.docker.com/build/building/best-practices/
docs: Compose file reference https://docs.docker.com/reference/compose-file/

An **image** is a packed file system plus a command. A **container** is a normal process running from it, fenced off by the kernel. It isn't a small virtual machine. On a Mac, Docker runs one hidden Linux machine to hold them.

```text
FROM golang:1.27 AS build
WORKDIR /src
COPY go.mod go.sum ./        # dependencies first: this layer is reused
RUN go mod download
COPY . .
RUN CGO_ENABLED=0 go build -o /app ./cmd/toolserver

FROM gcr.io/distroless/static:nonroot
COPY --from=build /app /app
ENTRYPOINT ["/app"]          # list form: signals reach your program
```

```sh
docker build -t toolserver .
docker run --rm -p 127.0.0.1:8080:8080 toolserver  # host:container
docker compose up --build; docker compose logs -f api
docker exec -it api sh                             # look around inside
```

- **`localhost` inside a container is the container.** Reach a neighbour by its Compose name (`db:5432`). Listen on `0.0.0.0` inside, publish on `127.0.0.1` outside.
- **What isn't in a volume is gone** when the container is.
- Each line is a cached layer. Put what changes rarely at the top.
- **A secret in any layer stays in the image**, even if a later line deletes it.
- Pin versions, don't run as root, and use `.dockerignore`.
- `ENTRYPOINT /app` without the brackets starts a shell that swallows SIGTERM. Then every stop takes ten seconds.

**Kubernetes** keeps many containers running across machines. Know what a pod, a deployment and a service are. A small team usually doesn't need it, and saying so is a senior answer.

## Debugging tools {#debugging}
keys: debugger, breakpoint, print, dlv, lldb, strace, lsof, htop, profiler, flame graph, devtools, core dump, memory leak, printf debugging
see: craft/debugging, go/toolchain, os/processes
docs: Delve https://github.com/go-delve/delve/tree/master/Documentation
docs: Chrome DevTools https://developer.chrome.com/docs/devtools

```sh
lsof -nP -iTCP:8080 -sTCP:LISTEN  # who has the port?
ps aux | grep toolserver          # is it running, and since when?
top -o cpu                        # macOS; htop is nicer
dlv test ./queue -- -test.run TestEnqueue   # step through a Go test
sample toolserver 5               # macOS: what is it doing right now?
```

- **Printing is respectable.** Print the value *and* a label, on both sides of the place you suspect. Most working engineers start here.
- **Use a debugger** when you don't know which variable matters. Stop once, look at everything.
- **A profiler** when it's slow. Never guess. The slow part is almost never where you think.
- **On Linux, `strace -f -p PID`** shows every call to the system. A program that hangs in silence suddenly explains itself.
- In a browser: the Network tab for "what was really sent", "Preserve log" for redirects, and the Performance tab for jank.

## SQL and SQLite at the prompt {#sql}
keys: database, select, join, psql, sqlite3, query, group by, index, explain, insert, where, null
see: data/sql, data/indexes, data/transactions
docs: SQLite command line https://sqlite.org/cli.html
docs: PostgreSQL tutorial https://www.postgresql.org/docs/current/tutorial.html

```text
SELECT u.name, count(o.id) AS orders
FROM users u
LEFT JOIN orders o ON o.user_id = u.id     -- LEFT keeps users with no orders
WHERE u.created_at > '2026-01-01'
GROUP BY u.id, u.name
HAVING count(o.id) < 3                     -- a filter on groups, after counting
ORDER BY orders DESC
LIMIT 20;
```

```sh
sqlite3 app.db '.schema users'
sqlite3 -header -column app.db 'SELECT * FROM users LIMIT 5'
psql "$DATABASE_URL" -c '\d users'
```

- **`NULL = NULL` isn't true.** Use `IS NULL`. `NOT IN` with a NULL in the list returns nothing at all.
- **Before an `UPDATE` or `DELETE`, run it as a `SELECT`** with the same `WHERE`. In production, wrap it in `BEGIN;` and look at the row count before `COMMIT;`.
- **Never build SQL by joining strings.** Pass parameters.
- SQLite is a real database, not a toy. One file, no server, plenty for a single machine.

## SSH and remote machines {#ssh}
keys: ssh key, remote server, scp, rsync, tunnel, port forward, permission denied publickey, known_hosts, tmux, agent, config
see: os/permissions, net/tls, net/ports
docs: OpenSSH manual pages https://www.openssh.com/manual.html

```sh
ssh-keygen -t ed25519 -C laptop        # a key pair; give it a passphrase
ssh -v me@server                       # why won't it connect?
ssh -L 5432:localhost:5432 me@server   # their database on my port 5432
rsync -avz --dry-run ./site/ me@server:/srv/site/   # look first, then without --dry-run
tmux new -s work                       # survives a lost connection; tmux attach -t work
```

- The **private** key never leaves your machine. Only the `.pub` file is copied to servers.
- `Permission denied (publickey)`: wrong user, wrong key, or key files others can read (`chmod 600`).
- `REMOTE HOST IDENTIFICATION HAS CHANGED`: the server was rebuilt, or someone is in the middle. Find out which before you delete the line.
- Put names in `~/.ssh/config`. Then `ssh prod` is enough.
- Don't forward your agent (`-A`) to machines you don't trust. Root there can use your keys while you're connected.

## Packages and versions {#packages}
keys: semver, npm, cargo, brew, lockfile, dependency, version range, upgrade, supply chain, postinstall, audit, mise, asdf, version manager
see: craft/dependencies, ts/tooling, go/modules
docs: Semantic Versioning https://semver.org/

**Semver:** `MAJOR.MINOR.PATCH`. Breaking, new, fix. It's a promise made by people, so it is sometimes wrong.

- `go.mod`, `package.json` and `Cargo.toml` say what you *want*. The lockfile says what you *got*. Commit both.
- Go picks the **lowest** version that satisfies everyone. npm and Cargo pick the **highest**. So Go builds rarely change under you, and npm needs its lockfile.
- `0.x` means "anything may change".
- Upgrade often in small steps. A project two years behind doesn't upgrade, it migrates.

**What runs at install time?**

- npm: `postinstall` scripts, on your machine, as you.
- Cargo: `build.rs` and proc macros, when you build.
- Go: nothing.

That difference is a real argument when choosing a stack, and few candidates know it.

## Vim, enough to be happy {#vim}
keys: neovim, nvim, vi, exit vim, quit, normal mode, insert mode, motions, dd, yank, search replace, lsp, editor
see: tools/shell, tools/search
docs: Neovim documentation https://neovim.io/doc/

You're in **normal** mode, where keys are commands. `i` starts typing, `Esc` goes back.

- **Leave:** `:wq` save and quit, `:q!` quit and throw away.
- **Move:** `w` / `b` by word, `0` / `$` line ends, `gg` / `G` file ends, `42G` line 42, `%` matching bracket.
- **Change = verb + what:** `ciw` change this word, `di"` delete inside quotes, `dap` delete a paragraph, `yy` copy the line, `p` paste.
- **`.` repeats the last change.** `u` undoes, `Ctrl-R` redoes.
- **Find:** `/text`, then `n`. `*` jumps to the next use of the word under the cursor.
- **Replace all:** `:%s/old/new/gc` asks each time.
- **With a language server:** `Ctrl-]` definition (many people map it to `gd`), `grr` references, `K` docs, `[d` and `]d` errors, `grn` rename. The `gr` keys are built in since Neovim 0.11.
- **Jump back** with `Ctrl-O`. Follow a call, read it, come back.

Learn three a week. Nobody learned all of them, and using arrow keys isn't a crime.
