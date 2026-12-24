# Engineering judgment

> What people usually only learn by getting it wrong. Take this shelf slowly, it's the one that ages best.

# Getting unstuck

## How to use this reference {#start}
keys: help, start here, how to learn, stuck, where to begin, search, overview, new language, learning
see: craft/errors, craft/debugging, craft/learning, craft/dictionary

**Stuck right now?** Read the first error under the probe. If there is an **Explain** line, click it. If not, type the strange word from the error into the search box.

**New to the language?** Open its first page. It's five minutes, and it's written for someone who already knows how to program.

**Got ten quiet minutes?** Read one page from *this* shelf. It's about the things that make other people trust your work.

**How to read a page**

- The top says what it's for. The code shows its shape. The bullets are the traps.
- *In conversation* is how you'd say it to a colleague or in an interview.
- The links go to the official documentation. That's always the last word, also over this reference.

**You don't need to know all this first.** Nobody does. Look it up when it hurts, use it once, and you'll own it. Reading everything in advance feels like progress, and mostly isn't.

You can also read it in any terminal: `"$SYMBIOTE_BIN" ref select`.

## Reading an error message {#errors}
keys: error message, stack trace, compiler error, how to read, first error, traceback, exception, build failed, line number
see: craft/debugging, go/switch-select, tools/search
docs: Go: Error handling FAQ https://go.dev/doc/faq#exceptions
docs: Rust: Error codes index https://doc.rust-lang.org/error_codes/error-index.html

Beginners look at an error and see a wall. Experienced people see an address.

1. **Take the first one.** Later errors are often caused by it. Fix one, run again.
2. **Find the address:** `queue.go:23:15` is file, line, column. Go there.
3. **Read the sentence slowly**, every word. `unexpected newline, expected :` tells you exactly what was missing.
4. **Look one line higher.** A missing bracket or comma is noticed late.
5. **Which kind is it?** *Won't compile*: it's about the text. *Test failed*: compare "got" with "want". *Crashed*: find the first line of the trace that is **your** file.

- `undefined: ch` isn't a puzzle. That name doesn't exist here. Is it spelled differently? From an example you copied? In another package?
- The same error after your fix? Check that you saved, and that you're running what you edited. Everyone loses an hour to this once a year.
- Searching the web? Take out your own names and paths, and keep the fixed part.

**It isn't an accusation.** It's the only colleague that always tells you exactly what's wrong and never gets tired of it.

## Debugging as a method {#debugging}
keys: bug, root cause, reproduce, hypothesis, bisect, rubber duck, stuck, isolate, troubleshooting, heisenbug, works on my machine
see: craft/errors, tools/debugging, tools/git-team, craft/reading
docs: Google SRE: Effective troubleshooting https://sre.google/sre-book/effective-troubleshooting/

**A bug means one of your beliefs is wrong.** Debugging is finding out which one.

1. **Make it happen on demand.** The smallest input, one command. This is half of the work, and you've got your test at the same time.
2. **Say what you expected and what you saw.** In a full sentence. Surprisingly often that's the end of it.
3. **Cut it in half.** Is the value right in the middle? Then the problem is after it. Works for code, data, and history (`git bisect`).
4. **One guess, one experiment.** Change one thing. If it didn't help, **put it back**.
5. **Find the cause, not only the cure.** "It works now, I don't know why" means it will be back.
6. **Look for its brothers.** Where else did you make the same mistake?

**When you're stuck**

- **What did you change last?** Boring question, best one.
- Check what you're *sure* of. Is this file even running? Put a deliberate error in it.
- Explain it to somebody, or to a duck. You'll stop mid-sentence.
- **Twenty minutes with no new information: change something.** Take a walk, ask, or go at it from the other side. Pushing harder at the same spot is the slowest way.

It's almost never the compiler.

## Reading code you didn't write {#reading}
keys: codebase, legacy code, new project, onboarding, understand code, explore, unfamiliar, chesterton's fence, documentation, blame
see: tools/search, tools/git, craft/debugging
docs: Google eng-practices: Navigating a change https://google.github.io/eng-practices/review/reviewer/navigate.html

You'll read ten times more code than you write. It's a skill of its own, and rarely taught.

- **Run it first.** Get it going, click around, break it. Then read.
- **Follow one request** from the outside to the database and back. One thin thread teaches more than twenty files read from top to bottom.
- **Start at the edges:** routes, `main`, the schema. **Data structures explain more than functions.**
- **Tests show how it's meant to be used.** Often they're the only honest documentation.
- **`git log` and `git blame` tell you why.** The strange line has a commit, the commit has a pull request, and somewhere in there is the outage it fixed.
- Change something small and see which test fails. That's a question to the code, and it answers.
- Write down what you learn. In two weeks you won't see any more what was confusing, and the next person needs exactly that.

**Chesterton's fence:** you find a fence across a road and see no reason for it. Then you *may not* remove it yet. First find out why it's there. "This is stupid" usually means "I don't know the story yet".

# Writing code people can live with

## Modelling the problem {#modeling}
keys: domain model, invariants, make illegal states unrepresentable, state machine, parse don't validate, types, data structure design, booleans, source of truth
see: ts/unions, rust/enums, data/sql, craft/naming
docs: Parse, don't validate, by Alexis King https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/

Get the data right, and the code nearly writes itself. Get it wrong, and you'll write the same `if` in thirty places.

- **What must always be true?** That's an *invariant*. "A paid order has a payment." "Reading and writing use the same key." Write it down. Most bugs are a broken one.
- **Make nonsense impossible to write.** One `status` instead of three booleans. A type for "checked email" instead of a string and good intentions.
- **Check once, at the door.** Turn raw input into a type that's always valid. Inside, trust it.
- **One owner per fact.** If two places know the total, one day they'll disagree. Work it out, or name the one that wins.
- **Draw the states.** Boxes and arrows, on paper. "Can a cancelled order be paid?" The arrows you hesitate about are the bugs you'd have shipped.
- **Use the words the business uses.** If they say "booking" and you say `ReservationEntity`, every conversation needs a translation.

**In conversation:** "What's the invariant here?" It's a five-word question that improves nearly any design discussion.

## Names and comments {#naming}
keys: variable names, function names, comments, readability, documentation, why not what, clean code, magic number, boolean parameter
see: craft/modeling, craft/abstraction, craft/review
docs: Google eng-practices: What to look for https://google.github.io/eng-practices/review/reviewer/looking-for.html

A name is the shortest documentation there is, and the only kind everyone reads.

- **Say what it is or does**, not how. `activeUsers`, not `filteredList2`.
- **Length follows distance.** `i` in a three-line loop. `maxUploadBytes` for the whole program.
- **Put the unit in the name:** `timeoutMs`, `priceCents`. Real spacecraft have been lost over units.
- **Yes/no names read as a question:** `isReady`, `hasAccess`. Never `notDisabled`.
- **Can't find a name?** Then it probably does two things. The trouble with the name is trouble with the design.
- `send(user, true, false)` tells nobody anything. Use named options or two functions.

**Comments are for *why*.** The code already says what.

```text
// Bad:  increment the counter
// Good: the bank counts days from 1, we count from 0
// Good: retried 5x on purpose, their load balancer drops the first request after idle
```

- **An outdated comment is worse than none.** Change it with the code, or delete it.
- The comment you want most in a year is "we tried the obvious thing, and here's why it failed".

## Abstraction: later than you think {#abstraction}
keys: dry, duplication, premature abstraction, yagni, rule of three, coupling, cohesion, deep module, simple, design pattern, refactor, solid, wrong abstraction, interface
see: craft/debt, go/interfaces, craft/laws
docs: The Wrong Abstraction, by Sandi Metz https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction

You're taught "don't repeat yourself". What experience teaches is the other half: **duplication is far cheaper than the wrong abstraction.**

**How it goes wrong.** Two pieces of code look alike. You join them. Then one needs an extra case, so you add a flag. Then another. Two years later one function has eight flags, and nobody dares to touch it. They weren't the same thing. They only looked it.

- **Do they change for the same reason?** Then join them. If not, they're twins by accident.
- **Wait for the third time.** By then you can see what really varies.
- **Already in the trap?** Go back. Copy the shared code into each caller, delete what that one doesn't need, and look again.
- **Good modules are deep:** a lot of work behind a small door. `file.read()` hides a disk, a cache and a file system. A class with ten methods that only pass things on hides nothing.
- **Delete test:** if you removed this layer, would the code get harder or simply shorter?
- **"We might need it later"**: later you'll know more, and it will be easier.

**Patterns are names, not goals.** "This is an adapter" is useful in a conversation. "Let's use more patterns" isn't.

## Tests worth having {#testing}
keys: unit test, integration test, tdd, coverage, mocking, flaky, test pyramid, regression, what to test, end to end, red green, property based
see: go/testing, rust/testing, ts/testing, craft/debugging
docs: Software Engineering at Google: Testing overview https://abseil.io/resources/swe-book/html/ch11.html

A test is good if it **fails when the behaviour breaks, and stays green when you only tidy up**. Everything else is a detail.

- **Test what it does, not how.** If renaming a private function breaks tests, they're glued to the inside.
- **Look at the edges:** empty, one, the limit, one more than the limit, twice, in the wrong order, at the same time.
- **Every bug gets a test first.** See it fail, fix it, see it pass. That bug won't come back.
- **See it red once.** A test that has never failed may be testing nothing.
- **Use the real thing when it's cheap:** a temporary folder, SQLite, a test server. Fake what is slow, costs money, or belongs to somebody else.
- **Coverage shows what you did *not* test.** 100% proves nothing. 20% says a lot.

**TDD, without religion.** Test first is wonderful when you know what should come out: parsers, calculations, bug fixes. It's awkward while you're still finding out what you want. Try things, throw them away, *then* write the test.

**Where practice bends the rules:** good engineers skip tests for glue code, prototypes and pure layout. They never skip them for money, permissions, or anything that deletes.

## Planning for failure {#failure}
keys: error handling, resilience, fail fast, graceful degradation, crash, retry, blast radius, defensive programming, partial failure, reliability
see: net/timeouts, go/errors, api/errors, craft/shipping
docs: Google SRE: Embracing risk https://sre.google/sre-book/embracing-risk/

Beginners write the code for when it works. The other half of the job is all the rest.

**Three questions for every line that leaves your program:** What if it fails? What if it's slow? What if it happened twice?

- **Fail early and loudly** on mistakes at home: wrong configuration, impossible states. Stop at start-up, not at the first customer.
- **Bend instead of breaking** for trouble abroad. No recommendations today? Show the page without them. Decide what is *essential*. Usually it's less than you think.
- **Never swallow an error.** Handle it, or pass it on with context. "It failed silently for three weeks" is a sentence you only want to say once.
- **Don't log and carry on** with half of the data. That turns a small failure into wrong data, which is far worse than an outage.
- **Order your steps so that a crash in between is harmless.** Save first, *then* say "saved". Write the new file, *then* swap it in.
- **Limit the damage.** One customer, one region, one feature behind a switch.

**In conversation:** walk through your own design and say where it breaks, before anybody asks. Nothing builds trust faster.

## Technical debt and refactoring {#debt}
keys: refactoring, legacy, rewrite, cleanup, boy scout rule, tech debt, quality vs speed, shortcut, todo, strangler fig, big rewrite
see: craft/abstraction, craft/shipping, craft/tradeoffs
docs: Martin Fowler: Technical debt quadrant https://martinfowler.com/bliki/TechnicalDebtQuadrant.html

**Debt is a loan, not a sin.** You ship sooner and pay a little on every later change. Taken on purpose it's a tool. Taken without noticing, it's just a mess.

- **Judge it by the interest.** Ugly code nobody touches costs nothing. Slightly awkward code you change every week costs a lot. Repair where you work.
- **Say so when you take one:** what you skipped, and what would make you come back. `// one worker only: fine below 50 jobs/s`.
- **Two hats.** Either you change behaviour, or you change structure. Never both in one commit.
- **Make the change easy, then make the easy change.** (Kent Beck) First refactor so that the feature fits. Then add the feature.
- **Leave it a bit better than you found it.** A bit. Not a 40-file surprise in a bug fix.

**The big rewrite** nearly always takes three times as long and forgets half of the things the old one did for good reasons. Replace it piece by piece: put the new part beside the old one, move the traffic over, delete the old one.

**How to get time for it:** don't ask for "a refactoring sprint". Say "exports take two days per format, and after this it's two hours".

# Working with others

## Code review, both sides {#review}
keys: pull request, feedback, reviewer, comments, nitpick, approve, lgtm, small pr, tone, disagreement
see: tools/git-team, craft/communication, craft/naming
docs: Google eng-practices: Code review https://google.github.io/eng-practices/review/
docs: Conventional comments https://conventionalcomments.org/

**The standard:** does this make the codebase better than it was? Not "is it perfect", and not "is it how I'd do it".

**When you review**

- **Big things first:** should this exist? Is it in the right place? What if it fails? Two at once? Is it safe? Style is the formatter's job.
- **Ask instead of accusing.** "What happens if the list is empty?" is kinder than "you forgot the empty list", and sometimes you're the one who missed something.
- **Say how much it matters.** `nit:` for taste. `blocking:` for real problems.
- **Say what's good**, and mean it.
- **Answer the same day.** A waiting pull request costs more than a mediocre comment.

**When you're reviewed**

- **You are not your code.** They're looking at the change, not at you. It gets easier after about the tenth one.
- If a reviewer didn't understand it, the next reader won't either. Fix the *code*, don't only explain in the thread.
- You can disagree. Give your reason once, clearly. If it's a matter of taste, let it go. Save it for what matters.
- Thank people who find real bugs. They've just saved your evening.

## Saying it clearly {#communication}
keys: explain, writing, status update, asking for help, meeting, disagree and commit, estimate, stakeholder, non technical, design doc, asking questions
see: craft/review, craft/estimates, craft/dictionary
docs: Google: Technical writing courses https://developers.google.com/tech-writing

Past a certain point, your career depends more on your sentences than on your code.

**Asking for help, so that people like helping you**

- What I want to do. What I tried. What happened (the exact message). What I think it is.
- "I'm trying to X. I expected Y and got Z. I've ruled out A and B." You'll solve a third of them while writing.
- **Ask after 20-30 minutes of real trying.** Asking at once wastes their time. Suffering for two days wastes everybody's.

**Reporting**

- **The conclusion first.** "It's fixed. Cause: an expired certificate. I've added an alert." Details after that, for those who want them.
- **Bad news early.** "This will be late" on Tuesday is information. On Friday it's a problem.
- Say what you *know*, what you *think*, and what you *don't know*. Keep the three apart.

**With people who don't program:** talk about what it means for them, not how it works. "Customers may see yesterday's prices for up to a minute" instead of "eventual consistency".

**"I don't know, I'll find out by tomorrow"** is one of the most senior sentences there is. Bluffing is what gives beginners away. Juniors hide what they don't know, seniors say it out loud and early.

## Estimates and planning {#estimates}
keys: estimate, deadline, story points, scope, planning, how long, project management, hofstadter's law, breaking down work, mvp, vertical slice
see: craft/communication, craft/tradeoffs, craft/shipping
docs: Basecamp: Shape Up https://basecamp.com/shapeup

You'll be wrong. The aim is to be wrong in a *useful* way.

- **Give a range and what it depends on.** "Two to four days. Four if their API has no test system."
- **Break it down until each piece is a day or less.** What you can't break down, you don't understand yet. That's where the risk is.
- **Riskiest part first.** If the thing that could kill the project comes last, you find out last.
- **A thin slice right through everything beats a finished layer.** One button that really saves is worth more than a perfect database with nothing on top.
- **What gets forgotten:** tests, review, deployment, migrating old data, waiting for people. It's often half of the total.
- **An estimate isn't a promise.** Say which one you're giving.

**When time runs short, cut scope.** Not quality, and not sleep. "We can have it on Friday without the export, or on Wednesday with it." Give people choices instead of a no.

**When it starts slipping, say it that day.** Everybody has been late. What people remember is whether they heard it from you.

## Working with AI {#ai}
keys: llm, claude, copilot, chatgpt, agent, prompt, vibe coding, hallucination, code generation, ai review, context
see: api/mcp-design, craft/review, craft/learning, craft/dependencies
docs: Anthropic: Prompt engineering https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/overview

An assistant is a very fast colleague who has read everything, remembers nothing about your project, and never says "I'm not sure" often enough.

- **You sign for it.** If you can't explain a line, it isn't ready to ship. "The AI wrote it" isn't an answer in a review or at 3 a.m.
- **Give it what a new colleague would need:** the goal, the limits, an example of how it's done here, and how to check that it works.
- **Give it a way to check itself.** A failing test, a compiler, a command to run. That changes the quality more than any clever wording.
- **Small steps.** Read a diff of 80 lines. Nobody really reads 2,000.
- **Where it slips:** functions that don't exist, last year's API, the happy path only, tests that check the bug, and too much code.
- **Package names can be invented**, and attackers register the ones models tend to make up. Look at a package before you install it.
- Text it reads (web pages, issues, emails) can contain instructions for it. Don't give it more access than the task needs.

**While you're learning:** try first, then ask. Ask *why*, not only *what*. Then close it and write it again. If you can't, you've watched, not learned. What stays rare, and gets more valuable, is knowing what to build and noticing when it's wrong.

# Running things

## Shipping without drama {#shipping}
keys: deploy, release, feature flag, rollback, canary, continuous delivery, incident, postmortem, blameless, on call, friday deploy, runbook, outage
see: tools/ci, craft/observability, data/migrations, craft/failure
docs: Google SRE: Postmortem culture https://sre.google/sre-book/postmortem-culture/
docs: DORA: Capabilities https://dora.dev/capabilities/

**Small and often is safer than big and rare.** Ten small releases: each is easy to understand and easy to take back. One big one: something breaks, and it could be any of 200 changes.

- **Before you ship, know how you'd go back.** If the answer is "we can't", that's the part to work on.
- **Deploying isn't releasing.** Ship the code switched off (*feature flag*), then turn it on for yourself, 1%, everybody. Then delete the flag.
- **Stay and watch.** Don't deploy and leave for lunch. That's all "never on a Friday" means.

**When it's burning**

1. **Stop the damage first**, understand it later. Roll back. "What changed last?" is right most of the time.
2. Say it out loud: "I'm on it, next news in 15 minutes." Silence makes everybody nervous.
3. One person leads, one works, one writes down what happens.
4. Change one thing at a time, even now. Especially now.

**Afterwards, no blame.** "Anna deleted the table" helps nobody. "One command could delete a table, with no question asked" is something you can fix. People who get blamed start hiding things, and then you're really blind.

You *will* break production. Everyone you admire has. What counts is what you say in the next ten minutes.

## Seeing what it does: logs, metrics, traces {#observability}
keys: logging, structured logs, metrics, tracing, opentelemetry, dashboard, alert, slo, correlation id, trace id, monitoring, prometheus, golden signals, slog
see: craft/shipping, tools/text, go/http
docs: OpenTelemetry: Observability primer https://opentelemetry.io/docs/concepts/observability-primer/
docs: Google SRE: Monitoring https://sre.google/sre-book/monitoring-distributed-systems/

Once it runs elsewhere, you can't add a print. You only have what you wrote down earlier.

- **Logs:** what happened, one event per line. **Metrics:** numbers over time, cheap, good for alerts. **Traces:** one request's path through all the parts, with times.

**Good logs**

- **Structured**, not prose: `{"event":"job_failed","job":"a1","attempt":3,"ms":120}`. You can count and filter that.
- **One id per request**, in every line, passed on to the next service. It's worth more than all the other fields together.
- Log *decisions* and *borders*: started, refused, tried again, gave up. Not "entering function".
- **Never** passwords, tokens or personal data. Logs get copied everywhere.

**Four numbers for any service:** how many requests, how many errors, how slow (p95 and p99, not the average), and how full.

**Alert on what users feel**, not on causes. "Checkout fails for 2%" gets someone out of bed. "CPU at 80%" doesn't. Every alert needs something to do. If people ignore it, delete it.

**A test for your logging:** take the last bug. Could you have found it from the logs alone? What was missing? Add exactly that.

## Security as a habit {#security}
keys: owasp, sql injection, xss, ssrf, secrets, least privilege, input validation, threat model, trust boundary, path traversal, command injection, vulnerability, cve, defense in depth, rate limit
see: api/auth, api/mcp-security, craft/dependencies, net/cookies
docs: OWASP Top 10 https://owasp.org/www-project-top-ten/
docs: OWASP Cheat Sheet Series https://cheatsheetseries.owasp.org/

You don't have to be a specialist. You need one habit: ask **"who controls this value?"**

**Data from outside must never become code.**

- In SQL: parameters, never glued strings.
- In HTML: `textContent`, or a framework that escapes. Not `innerHTML`.
- In a shell: a list of arguments, not one string.
- In a path: stay inside one folder. In a URL your server fetches: refuse internal addresses.

**The rest of the short list**

- **Check permission on the server, for every object, every time.** A hidden button protects nothing.
- **Limit everything from outside:** size, length, depth, time, how often. *Before* you parse it.
- **As little access as possible**, for people, services and tokens. When it goes wrong, that's the size of the damage.
- **Secrets never go into Git, logs or URLs.** Leaked? Replace it first, discuss it after.
- **Don't invent cryptography.** Not even a little.
- **Say no by default.** A list of what's allowed ages well. A list of what's forbidden always has a gap.

**Four questions for any design:** What are we building? What could go wrong? What do we do about it? Did we do a good job? That's threat modelling. Fifteen minutes at a whiteboard is plenty.

## Choosing dependencies {#dependencies}
keys: library, package, supply chain, postinstall, typosquatting, build vs buy, framework, maintained, license, left-pad, xz backdoor, boring technology, vendor lock in
see: tools/packages, craft/security, craft/tradeoffs
docs: Choose Boring Technology, by Dan McKinley https://boringtechnology.club/
docs: OpenSSF: Evaluating open source https://best.openssf.org/Concise-Guide-for-Evaluating-Open-Source-Software

Every dependency is code you didn't read, by people you don't know, running with your permissions. Sometimes that's a great deal. Decide it, don't drift into it.

**Before you add one**

- Could I write the part I need in an hour? Then do.
- Is it alive? Releases, answered issues, more than one maintainer.
- What does *it* bring along? One package can mean 80.
- Does it run anything while installing?
- How hard is it to get rid of? Wrap it if it would spread through all your code.

**Do use one for:** cryptography, time zones, database drivers, parsers for difficult formats. Whatever is hard and dangerous to get wrong.

**These things happen:** `event-stream` (2018) was handed to a friendly stranger, who added a thief. `xz` (2024, CVE-2024-3094) had a back door, prepared over years by a "helpful" maintainer. The Shai-Hulud worm (2025) spread by itself through npm packages. Pin versions, keep lockfiles, turn install scripts off, and don't take releases that are hours old.

**Boring technology.** You have about three "new and exciting" tokens per company. Spend them on what makes your product special, not on the database.

# Perspective

## Trade-offs: there is no best {#tradeoffs}
keys: it depends, trade off, decision, senior, adr, one way door, reversible, cost, pragmatic, build vs buy, good enough, perfect
see: craft/system-design, craft/debt, craft/laws
docs: Architecture decision records https://adr.github.io/

Juniors ask "what's the best way?". Seniors ask "best *for what*, and what does it cost?". That's most of the difference.

- **"It depends" is only half a sentence.** The senior half is *on what*. "It depends on whether losing the last second of data is acceptable. If yes, A. If not, B."
- **Can we take it back?** Two-way doors: decide quickly and move on. One-way doors (public API, data format, choice of database): take your time.
- **Name what you give up.** An option with only advantages is one you haven't understood yet.
- **"Do nothing" is on the list.** So is "do it by hand, twice a year".
- **Good enough is a decision, not laziness.** The question isn't "could it be better?" but "is that the best use of this week?".
- **Write big decisions down**, half a page: the situation, what we chose, why, and what would change our minds. In a year someone will ask, and it'll be you.

**Correct versus pragmatic.** The book is written for the general case. You have a special one. A script that runs once needs no architecture. Copy, paste, delete. Knowing the rule *and* why it doesn't apply here is mastery. Not knowing the rule is luck.

## Laws people quote {#laws}
keys: conway's law, hyrum's law, gall's law, goodhart's law, brooks's law, murphy, parkinson, postel's law, law of leaky abstractions, second system, pareto, kernighan, principles, sayings
see: craft/tradeoffs, craft/abstraction, api/evolution
docs: Hacker Laws https://github.com/dwmkerr/hacker-laws

Short sentences that hold a lot of scar tissue. People will use them around you.

- **Gall:** a complex system that works grew out of a simple one that worked. *So start with something small that runs.*
- **Conway:** software ends up shaped like the organisation that builds it. *Three teams, three services, whether that made sense or not.*
- **Hyrum:** whatever your API does, someone relies on it, promised or not.
- **Brooks:** adding people to a late project makes it later. *Explaining takes time from those who know.*
- **Goodhart:** when a measure becomes a target, it stops being a good measure. *Ask for 90% coverage and you'll get tests that check nothing.*
- **Leaky abstractions (Spolsky):** every layer that hides something lets it through sometimes. *That's why knowing the layer below pays off.*
- **Kernighan:** debugging is twice as hard as writing. *So if you write it as cleverly as you can, you're not clever enough to debug it.*
- **Knuth:** "premature optimization is the root of all evil", *in about 97% of the code. The sentence goes on: don't miss the other 3%.*
- **Postel:** be strict in what you send and generous in what you accept. *Today many disagree with the second half: generosity turns mistakes into standards.*
- **Hofstadter:** it always takes longer than you expect, even when you take this law into account.

## System design, in a conversation {#system-design}
keys: system design interview, architecture, whiteboard, requirements, capacity, diagram, components, design a url shortener, high level design, bottleneck
see: data/scaling, craft/tradeoffs, net/request, cs/queues
docs: Google SRE: Introducing non-abstract large system design https://sre.google/workbook/non-abstract-design/

It works the same at a whiteboard and at work. They don't want to see the right answer. They want to see how you think.

1. **Ask before you draw.** Who uses it? What must it do, and what *not*? How many, how fast, how fresh? May it lose anything?
2. **Rough numbers.** 10 million a day is about 120 per second, and maybe 500 at the peak. That's one good machine, and you've just avoided designing for a planet.
3. **The simplest thing that works:** client, one service, one database. Draw it.
4. **Follow one request** through it, aloud. Then one *write*.
5. **The data:** tables, keys, the two most important queries.
6. **Now break it.** This part dies. That one is slow. Twice the same message. Ten times the load. Fix the worst.
7. **Say what you left out**, and when you'd add it.

**What gives beginners away:** Kafka, Kubernetes and microservices in the first minute, with no reason. **What impresses:** "I'd start with Postgres. At around X writes per second I'd look at Y."

**Practise on your own project.** Draw the path of one request in your capstone and defend every box. That beats any famous example, because you know the answers.

## Learning a new stack quickly {#learning}
keys: learn language, new framework, study, tutorial hell, deliberate practice, spaced repetition, imposter syndrome, career, growth, junior to senior
see: craft/start, craft/reading, craft/ai
docs: Teach Yourself Programming in Ten Years, by Peter Norvig https://norvig.com/21-days.html

**You're not starting from zero.** A loop is a loop. What's really new in a language is little: how it handles errors, memory, several things at once, and packages. Learn those four first.

- **Build something small and real in the first hour.** Reading without a problem doesn't stick.
- **Read excellent code early:** the standard library, a well-known small project. You're learning the accent, not only the words.
- **Write it their way**, even if it feels wrong. Go written like Java is bad Go. Complain after a month, not on day one.
- **Predict, then run.** "I think this prints 3." Being wrong is where the learning happens.
- **From memory, the next day.** Delete it and write it again. It's uncomfortable, and it works.
- **Tutorials feel good because someone else does the thinking.** Stop as soon as you could try something yourself.

**It feels slow, then suddenly it doesn't.** That stretch of feeling stupid is what learning feels like from the inside. It isn't a sign that you're not made for this. People with twenty years behind them feel it every time they pick up something new. They just know that it passes.

## What senior means {#senior}
keys: senior engineer, mid level, promotion, career, ownership, leadership, mentoring, impact, seniority, soft skills, confidence, interview
see: craft/tradeoffs, craft/communication, craft/dictionary
docs: Staff Engineer: Stories and guides https://staffeng.com/guides/

It isn't knowing more syntax. It's how much *uncertainty* somebody can hand you.

- **Junior:** give me a clear task, and I'll do it.
- **Mid-level:** give me a problem, and I'll come back with a solution that fits in here.
- **Senior:** give me a goal. I'll find out which problem is the right one, say what it costs, bring people along, and still be there when it breaks.

**You can start with that today, at any level**

- **Finish things.** Merged, deployed, checked, old code deleted, people told. The last 10% is where trust comes from.
- **Ask what it's for.** The best solution is sometimes a sentence: "do we need this at all?"
- **Leave things that help others:** a script, a clear error message, half a page of notes.
- **Think out loud**, including your doubts. That's how others can correct you, and learn from you.
- **Change your mind in public.** "Good point, I was wrong." It costs nothing and earns a lot.
- **Make the people around you better.** At some point that's the job.

**The calm you notice in them** isn't knowing the answer. It's having been lost many times before, and knowing how one finds the way out.

## Words engineers use {#dictionary}
keys: jargon, vocabulary, terms, glossary, meaning, slang, bikeshedding, yak shaving, footgun, happy path, edge case, load bearing, greenfield, blast radius, bus factor, sound like an engineer
see: craft/laws, craft/communication, craft/senior

- **Happy path:** everything goes right. **Edge case:** the odd inputs at the border.
- **Footgun:** a feature that makes it easy to hurt yourself.
- **Load-bearing:** looks unimportant, and everything falls down without it.
- **Yak shaving:** fixing A needs B, which needs C, and now it's evening. **Bikeshedding:** long debates about the colour, because the hard part is hard to discuss.
- **Blast radius:** how much breaks if this breaks.
- **Bus factor:** how many people would have to vanish before nobody understands it. One is bad.
- **Greenfield:** starting fresh. **Legacy:** old, and earning the money.
- **Source of truth:** the copy that wins when they disagree.
- **Idempotent:** doing it twice is the same as doing it once.
- **Invariant:** what must always be true.
- **Backpressure:** "slow down, I'm full."
- **Hot path:** the code that runs all the time. The only place where small speed-ups matter.
- **Smoke test:** switch it on and see if smoke comes out.
- **Dogfooding:** using your own product.
- **Rubber-ducking:** explaining it to someone who doesn't answer.
- **Nit:** a tiny remark you may ignore. **LGTM:** looks good to me. **WIP:** not finished. **RFC:** please comment on my plan.

**Use them when they save time, not to impress.** The best engineers you'll meet use the simplest words in the room. If you can explain it without the term, you've understood it. If you can only say the term, you haven't yet.
