# Data & distributed systems

> Where state lives, and what stays true when machines, networks and people fail.

# Databases

## Modelling data and SQL {#sql}
keys: schema, table, foreign key, normalization, join, primary key, constraint, null, nosql, postgres vs mongo, uuid, relational, orm, n+1
see: tools/sql, data/indexes, craft/modeling
docs: PostgreSQL: Constraints https://www.postgresql.org/docs/current/ddl-constraints.html
docs: Use The Index, Luke https://use-the-index-luke.com/

**Which database?** Postgres. SQLite if it's one machine. Pick something else when you can name what Postgres can't do for you. Nobody was ever fired for this answer, and it's nearly always right.

- **Store each fact once.** Two copies will disagree one day. Copy later, on purpose, for speed.
- **Let the database guard the rules:** `NOT NULL`, `UNIQUE`, `CHECK`, foreign keys. Code has bugs, runs in several versions at once, and somebody will edit by hand. The constraint holds.
- **Many-to-many** needs a table in between. That table often turns out to be a thing with a name: *membership*, *enrolment*.
- **Keep the event, not only the state.** "Balance: 40" can't answer "why?". A list of payments can.
- A `status` column with `deleted_at`, `is_active` and `archived` beside it is three answers to one question.
- **Ids:** a counter is small and quick, and shows how many customers you have. UUIDv7 can be made anywhere and still sorts by time.

**ORMs** are fine for simple reading and writing. Turn on the query log and look: a loop that touches `order.customer` can send one query per row.

Your schema outlives your code, usually by years. It deserves the longest review.

## Indexes and slow queries {#indexes}
keys: explain, explain analyze, b-tree, composite index, full table scan, seq scan, slow query, covering index, query plan, selectivity
see: data/sql, cs/big-o, cs/performance
docs: PostgreSQL: Using EXPLAIN https://www.postgresql.org/docs/current/using-explain.html
docs: SQLite: Query planning https://sqlite.org/queryplanner.html

Without an index the database reads **every row**. An index is a sorted copy of some columns that points back at the rows. Like the one at the back of a book.

```text
CREATE INDEX orders_user_created ON orders (user_id, created_at DESC);

EXPLAIN ANALYZE
SELECT * FROM orders WHERE user_id = 7 ORDER BY created_at DESC LIMIT 20;
```

- **Order of columns matters.** `(user_id, created_at)` helps with `user_id`, and with both. Not with `created_at` alone. Think of a phone book: sorted by surname, useless for first names.
- **Equality first, then the range or the sorting.**
- **A function hides the column.** `WHERE lower(email) = ...` can't use an index on `email`. Index the expression.
- `LIKE '%text'` can't use a normal index. `LIKE 'text%'` can.
- **Every index makes writing slower** and takes space. Add them for queries you have, not for ones you imagine.
- In the plan, look for `Seq Scan` on a big table, and for estimates far from the real row counts.
- **Test with realistic amounts.** With 50 rows everything is fast.
- On a busy Postgres table use `CREATE INDEX CONCURRENTLY`. The plain one blocks every write.

## Transactions and isolation {#transactions}
keys: acid, begin commit rollback, isolation level, read committed, serializable, lost update, select for update, optimistic locking, version column, deadlock, atomic, write skew, version conflict
see: cs/concurrency, api/idempotency, os/durability
docs: PostgreSQL: Transaction isolation https://www.postgresql.org/docs/current/transaction-iso.html

A transaction is **all or nothing**: either every change happens, or none.

**What people get wrong:** a transaction alone doesn't stop two of them from getting in each other's way. In Postgres's default level, this loses money:

```text
A: SELECT balance -> 100          B: SELECT balance -> 100
A: UPDATE ... SET balance = 20    B: UPDATE ... SET balance = 20
```

**Four ways out**

1. **Let the database do the arithmetic**, with the rule inside: `UPDATE accounts SET balance = balance - 80 WHERE id = 1 AND balance >= 80`. Then check that one row changed. The simplest and usually the best.
2. **Lock the row first:** `SELECT ... FOR UPDATE`. Others wait.
3. **Optimistic:** keep a `version`. `UPDATE ... WHERE id = 1 AND version = 7`. Zero rows changed means somebody was faster: read again and decide again. Good when clashes are rare.
4. **`SERIALIZABLE`:** the database behaves as if they ran one by one, and rejects some. You must retry those.

- **Keep them short.** Never wait for a person or another service inside one.
- **An email can't be rolled back.** Write "send this" into a table in the same transaction and let a worker send it. That's the *outbox* pattern.
- Take rows in the same order everywhere, and most deadlocks disappear.

## Changing a schema in production {#migrations}
keys: migration, alter table, zero downtime, backfill, expand contract, rollback, column rename, lock timeout, deploy order
see: api/evolution, craft/shipping, data/sql
docs: PostgreSQL: ALTER TABLE https://www.postgresql.org/docs/current/sql-altertable.html

While you deploy, **old and new code run at the same time** against one database. So each step has to work for both.

Renaming a column safely takes five steps:

1. Add the new column. Allow it to be empty.
2. Deploy code that writes both and reads the old one.
3. Copy the old rows over, in small batches.
4. Deploy code that reads the new one. Then stop writing the old one.
5. Days later, drop the old column.

It feels slow. It is what "no downtime" means.

- **An `ALTER TABLE` can wait for a lock and make everybody behind it wait too.** Set `lock_timeout` to a few seconds and try again.
- **Migrations go forward.** A "down" script can't bring deleted data back. Your real way back is the previous code still working with the new schema.
- Test it on a copy of real size. One second on your laptop can be forty minutes in production.
- **Have you ever restored a backup?** If not, you don't have backups, you have hopes.

# Moving parts

## Caching {#caching}
keys: cache invalidation, ttl, lru, redis, cache aside, stampede, thundering herd, stale data, cache key, eviction, memoize, write through, singleflight
see: net/caching, cs/hashing, os/memory
docs: AWS Builders' Library: Caching challenges and strategies https://aws.amazon.com/builders-library/caching-challenges-and-strategies/

"There are only two hard things in computer science: cache invalidation and naming things."

**Before you add one, ask:** can I make the slow thing fast instead? An index is easier to live with than a cache. Every cache is a second copy of the truth.

**The usual pattern (cache-aside):** look in the cache. Missing? Ask the database, store it with a time limit, return it.

**Five questions, and you've designed it**

1. **What's in the key?** Everything the answer depends on: user, language, version.
2. **How old may it be?** Say a number. "60 seconds is fine for a price list" is a product decision.
3. **What goes when it's full?** Usually the least recently used.
4. **What if a popular entry runs out and 1,000 requests miss at once?** Let one fetch, and the others wait for it (*singleflight*). Vary the time limits a bit.
5. **What if the cache is down?** If the database can't take the full load, the cache isn't an optimisation any more. It's a part you can't lose.

- **A cache may forget anything at any time.** If losing it loses data, it was a database.
- Don't cache errors for long, and never the result of an action like "send mail".

## Queues and background jobs {#queues}
keys: message queue, kafka, rabbitmq, sqs, worker, visibility timeout, lease, heartbeat, dead letter queue, at least once, retry, consumer, job queue, offset, ack
see: cs/queues, api/idempotency, data/logs, net/timeouts
docs: Amazon SQS: Visibility timeout https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-visibility-timeout.html
docs: PostgreSQL: SKIP LOCKED https://www.postgresql.org/docs/current/sql-select.html

Use one when the caller doesn't need the result now: emails, thumbnails, reports, calls to a shaky service.

**How a job isn't lost when a worker dies.** Taking a job only *hides* it for a while (a *lease* or *visibility timeout*). The worker says "done" at the end. If it dies, the time runs out and somebody else gets the job.

**So a job can run twice:** the worker finished and died before saying "done", or was slow and the lease ran out. That's *at least once*, and every serious queue works like this. **Your handler has to cope with doing it twice.**

- **Long jobs renew their lease** as they go (a *heartbeat*).
- **Retry with growing pauses**, then move it to a *dead-letter* list a person looks at. Without that, one poisonous job comes back forever.
- **Put ids in the message, not the whole object.** By the time it runs, the object has changed.
- **Watch the age of the oldest job**, not only how many there are.
- **You may not need a new system.** A Postgres table with `FOR UPDATE SKIP LOCKED` handles thousands of jobs a minute, and shares your transactions.

**Queue or log?** In a queue (SQS, RabbitMQ), a finished job is gone. A log (Kafka) keeps everything, and each reader remembers its own place.

## Logs, events and replay {#logs}
keys: append only, event sourcing, write ahead log, snapshot, compaction, offset, replay, kafka, tombstone, cqrs, wal, projection, checkpoint, last write wins
see: os/durability, data/queues, data/transactions
docs: Martin Fowler: Event Sourcing https://martinfowler.com/eaaDev/EventSourcing.html
docs: SQLite: Write-Ahead Logging https://sqlite.org/wal.html

An **append-only log** is a list of what happened, in order. You only ever add to the end. Databases, Kafka and Git are all built on one.

**Why it's so useful:** the current state is just the log, added up. Lose the state and you can work it out again. Two readers of the same log reach the same state.

- **Offset:** a reader's place in the log. Save it *together with* the result, or after it. Save it first and a crash skips an event.
- **Seen this offset already?** Ignore it. **A gap?** Stop. Something is missing.
- **Snapshot:** the state up to some point, so you don't start from zero. It's a cache. *Snapshot plus the rest* must equal *everything from the start*. Test exactly that, at every position.
- **Compaction:** keep only the newest entry per key. A deletion needs a marker (*tombstone*), or an old value comes back to life.

**Event sourcing** makes the log your main data. Great for money and audits. The price is real: old event formats live forever, and every list on a screen is something you have to build. Use it for the one part that needs it, not for the whole application.

## What distributed means {#distributed}
keys: cap theorem, consistency, eventual consistency, partition, partial failure, exactly once, consensus, raft, leader election, split brain, replication, quorum, clock skew, two generals
see: net/timeouts, api/idempotency, os/time, data/scaling
docs: Jepsen: Consistency models https://jepsen.io/consistency
docs: Google SRE: Managing critical state https://sre.google/sre-book/managing-critical-state/

You have a distributed system as soon as two computers have to agree. A browser and a server are enough.

**The one new problem is *partial failure*.** You send a request and hear nothing. Is the other side dead? Slow? Finished, with a lost answer? **You can't tell.** Everything else follows from that.

- **Exactly-once delivery doesn't exist.** Choose *at most once* (may get lost) or *at least once* (may repeat). Nearly everybody takes the second and makes repeats harmless.
- **CAP, in honest words:** when the network between two halves breaks, you either refuse some requests (stay consistent) or answer with possibly old data (stay available). It only bites *during* a break. The rest of the time the trade is speed against freshness.
- **Eventual consistency:** copies agree after a while. The bug users see: they save, reload, and the change is gone. Cure: let people read their own writes from the main copy.
- **A dead leader may only be slow.** It wakes up and goes on writing beside the new one. Give each leader a rising number, and refuse the old ones (a *fencing token*).
- **Consensus** (Raft, Paxos) lets a majority agree. Use etcd or your database. Don't write your own.

**What experienced people do:** avoid it. One machine with a good database goes further than most people think, and you can sleep at night.

## Scaling, in the order that works {#scaling}
keys: horizontal scaling, vertical scaling, sharding, read replica, microservices, monolith, stateless, bottleneck, capacity, system design, load, connection pool
see: data/caching, data/indexes, net/proxies, craft/system-design
docs: Google SRE: Handling overload https://sre.google/sre-book/handling-overload/

1. **Measure.** Find the *one* thing that is full: CPU, memory, disk, connections, a lock.
2. **Fix the query.** An index or a join is often 100 times faster, for free.
3. **A bigger machine.** Boring, quick, and it keeps the design simple. Modern servers are huge.
4. **Cache** what is read a lot.
5. **More copies of the stateless part**, behind a load balancer.
6. **Copies of the database for reading.** They lag a little behind.
7. **Split the data** (*sharding*). Hard to undo. Joins and transactions across parts are gone. Last resort.

- **More servers can make it worse.** Each opens connections, and the database chokes on them. Use a pool with a limit.
- **Monolith or microservices?** Services solve a problem of *people*: many teams that need to release on their own. They add network, versions and debugging to every feature. Start with one program that has clean borders inside.
- Know your numbers: requests per second at the peak, amount of data, and how both grow. A million requests a day is only 12 per second on average.

**In conversation:** "The first thing to break will be X, at about Y. Then I'd do Z." Three blanks, and you sound like someone who has run things.
