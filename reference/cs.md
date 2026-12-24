# Computer science

> The handful of ideas that keep coming back, in the size you need them at work.

# Cost

## Big O without fear {#big-o}
keys: complexity, time complexity, space complexity, O(n), O(1), O(log n), n squared, quadratic, amortized, performance, interview, scale
see: cs/choosing, cs/performance, cs/search-sort
docs: MIT OCW 6.006: Introduction to Algorithms https://ocw.mit.edu/courses/6-006-introduction-to-algorithms-spring-2020/

Big O says how the work **grows** when the input grows. It doesn't say how fast something is.

With a million items, at roughly 100 million simple steps a second:

- **O(1)**, **O(log n)**: instant. A hash lookup. A binary search takes 20 steps.
- **O(n)**: about 10 ms. One loop.
- **O(n log n)**: about 0.2 s. Sorting.
- **O(n²)**: close to 3 hours. A loop inside a loop.
- **O(2ⁿ)**: never. Trying every combination stops being possible at around 30 items.

**How to see it in code**

- A loop in a loop over the same data: n². A **hidden** loop counts too: `list.includes(x)` inside a `for`, or a query inside a `for`.
- Halving each time: log n.
- The fix for most n² code: put one side into a hash map first.

**In real life**

- For ten items nothing matters. A plain list is often faster than a map there.
- *Which* n? Three loops over 5 columns are fine. One over all customers may not be.
- "Amortized O(1)" (adding to a dynamic array) means cheap on average, with an expensive step now and then.

**In conversation:** give the time, then the memory, then the trade: "O(n) instead of O(n²), and it costs a map of n entries."

## Choosing a data structure {#choosing}
keys: array, list, hash map, set, stack, queue, heap, priority queue, linked list, tree, dictionary, data structure, lookup, deque, when to use
see: cs/big-o, cs/hashing, cs/trees-graphs
docs: Big-O cheat sheet https://www.bigocheatsheet.com/

Ask **what you do most often**, then pick:

- **Walk through it, or get item number i:** array. The default. It wins more often than theory says.
- **"Have I seen this?", "find by key":** hash map or set.
- **Last in, first out:** stack. Undo, matching brackets, depth-first search.
- **First in, first out:** queue. Jobs, breadth-first search.
- **Always the smallest or largest next:** heap. Top 10 of a million, timers, shortest path.
- **Sorted, and ranges ("all from A to F"):** a sorted array, or a B-tree, which is what a database index is.
- **Move or remove from the middle, given a pointer:** linked list. Rare, except inside an LRU cache.
- **Things that point at things:** graph, stored as `map[node][]neighbour`.

**Two together are often the answer.** An LRU cache is a hash map (find it fast) plus a linked list (know who's oldest). They have to agree at all times, so change both in one place.

**What experienced people do.** Array and hash map for 95% of the code. The rest when a measurement or the problem itself asks for it.

## Hashing {#hashing}
keys: hash function, hash map, collision, sha256, md5, checksum, crc32, cache key, password hash, bloom filter, consistent hashing, digest
see: cs/choosing, api/auth, data/caching
docs: OWASP: Password storage https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html

A hash turns any data into a short number. Same input, same number. Four jobs, four different tools:

- **Find a bucket fast** (hash maps): quick and random-looking. Built into your language.
- **Notice accidents** (CRC32): a flipped bit, a torn write. Gives **no** protection against a person.
- **Fingerprint content** (SHA-256): nobody can make two inputs that match. File names, signatures, deduplication. MD5 and SHA-1 are broken for this.
- **Store passwords** (Argon2id, bcrypt): **slow on purpose**, with a salt. SHA-256 is far too fast here.

**Making a key from several parts.** `a + b` is ambiguous: `"ab" + "c"` equals `"a" + "bc"`. Even a separator fails if a part can contain it. Write each part's length first, or hash a structured form.

**A key has to contain everything the answer depends on.** Forget the user id and one person sees another's data. That's the most expensive cache bug there is.

Keys in a hash map must not change while they're in there, and two equal keys need equal hashes.

## Performance: measure, then think {#performance}
keys: optimize, profiling, latency, throughput, p99, percentile, benchmark, slow, bottleneck, cache locality, n+1, premature optimization, latency numbers
see: cs/big-o, craft/observability, os/memory
docs: Google SRE: Monitoring distributed systems https://sre.google/sre-book/monitoring-distributed-systems/

**Orders of magnitude to remember**

- Main memory: 100 ns. SSD read: 0.1 ms. Same data centre: 0.5 ms. Another continent: 100 ms.
- So one careless network call costs more than a million simple steps.

That's why slow programs are usually slow for one of these reasons, in this order:

1. **Too many round trips.** A query per row (the "N+1" problem). Fetch them together.
2. **A missing index**, so the database reads everything.
3. **Work nobody needs**: fields never shown, answers never cached.
4. **An accidental n²**.
5. Slow code. Far behind the others.

**Averages lie.** If the average is 50 ms and one in a hundred takes 4 s, a page with 30 requests is slow for one visitor in four. Look at p50, p95 and p99.

**Latency** is how long one takes. **Throughput** is how many per second. Batching helps the second and hurts the first.

# Techniques

## Searching and sorting {#search-sort}
keys: binary search, sort, two pointers, sliding window, prefix sum, quicksort, merge sort, stable sort, off by one, bisect, comparator
see: cs/big-o, cs/choosing, cs/recursion
docs: Go: Package sort, Search https://pkg.go.dev/sort#Search

**You will never write a sort at work.** You'll choose what to compare, and notice that sorted data makes the next step easy.

- **Binary search:** sorted data, halve it each time. Better idea: "find the first place where the answer turns from no to yes". That also works on questions ("smallest server size that copes"), and it's what `git bisect` does.
- **Two pointers:** one from each end, or a slow one and a fast one. Pairs in a sorted list, removing duplicates in place.
- **Sliding window:** the best *run of neighbours*. Grow on the right, shrink on the left when it breaks the rule. Each item enters and leaves once, so it's O(n).
- **Running totals:** save the sum up to each place. Any range is then one subtraction.

**Off by one.** Use half-open ranges `[start, end)`: the length is `end - start`, an empty one is `start == end`, and neighbours fit together. Then test 0 items, 1 item, and the last one.

**A comparator has to be consistent.** If a < b and b < c, then a < c. Break that and you get random orders or a crash. Add a tie-breaker (the id), so the same data always looks the same.

## Recursion and dynamic programming {#recursion}
keys: base case, call stack, memoization, dynamic programming, dp, backtracking, divide and conquer, stack overflow, overlapping subproblems, permutations
see: cs/trees-graphs, cs/big-o
docs: MIT OCW 6.006: Dynamic programming https://ocw.mit.edu/courses/6-006-introduction-to-algorithms-spring-2020/resources/lecture-15-dynamic-programming-part-1-srtbot-fib-dags-bowling/

A function that calls itself on something smaller. Two questions:

1. When is it so small that the answer is obvious? (the *base case*, written first)
2. If I trust the smaller answer, how do I make mine from it?

**The trick is the trust.** Don't trace every level in your head. Check the base case and one step.

- **Good for:** trees, nested data, "try every choice".
- **Not for:** plain lists. Use a loop. A list of 100,000 deep recursions overflows the stack in most languages.
- Input from outside can be nested on purpose. Put a limit on the depth.

**Dynamic programming** is recursion that remembers. If the same small question comes up again and again, store its answer (*memoization*). It turns 2ⁿ into something you can wait for.

How to find it: write the slow recursive version, look at which arguments really change, and cache on those. You'll rarely need it at work outside of interviews, text diffs and pricing rules.

## Trees and graphs {#trees-graphs}
keys: bfs, dfs, breadth first, depth first, topological sort, cycle, shortest path, dijkstra, dependency graph, binary tree, traversal, visited set, dag
see: cs/recursion, cs/choosing
docs: MIT OCW 6.006: Breadth-first search https://ocw.mit.edu/courses/6-006-introduction-to-algorithms-spring-2020/resources/lecture-9-breadth-first-search/

You meet them without the names: folders, HTML, imports, org charts, build steps, who-follows-whom.

```go
func reach(graph map[string][]string, start string) []string {
	seen := map[string]bool{start: true} // without this, a cycle runs forever
	queue := []string{start}
	var order []string
	for len(queue) > 0 {
		n := queue[0] // first in, first out = nearest first
		queue = queue[1:]
		order = append(order, n)
		for _, next := range graph[n] {
			if !seen[next] {
				seen[next] = true // mark when you add it, not when you take it out
				queue = append(queue, next)
			}
		}
	}
	return order
}
```

- **Breadth first (queue):** fewest steps. "How many hops?"
- **Depth first (stack or recursion):** "is there a way at all?", cycles, whole sub-trees.
- **Dijkstra:** breadth first with a heap, when the steps have different costs.
- **Topological sort:** an order in which everything comes after what it needs. Builds, migrations, course plans. If there isn't one, there's a cycle, and that's the useful error message.

# Hard things

## Concurrency: what can go wrong {#concurrency}
keys: race condition, deadlock, atomic, lock, critical section, check then act, livelock, starvation, thread safe, lost update, immutable, toctou
see: go/mutex, os/threads, data/transactions, rust/smart-pointers
docs: Go: The Go Memory Model https://go.dev/ref/mem

Trouble needs three things: **shared**, **changing**, **at the same time**. Take one away and it's gone. That's the whole strategy:

- **Don't share:** each worker owns its data and passes messages.
- **Don't change:** immutable data can be read by everyone.
- **Not at the same time:** a lock.

**The four usual suspects**

- **Race condition:** the result depends on who's first. The most common shape is *check, then act*: "is the name free? then take it". Another one gets in between. It happens with files, databases and web requests, not only with threads.
- **Lost update:** two read 100, both add 10, both write 110.
- **Deadlock:** A holds one lock and waits for B's, and B waits for A's. Cure: everybody takes locks in the same order, holds them briefly, and never calls foreign code while holding one.
- **Starvation:** someone never gets a turn.

**They hide.** Works 9,999 times, fails under load, disappears when you add a print. So don't test your way to safety. Reason about it: *which lock protects this, and who can touch it without the lock?*

**In conversation:** "What happens if two of these run at once?" Ask it about every feature. You'll find real bugs.

## Numbers that lie {#numbers}
keys: float, 0.1 + 0.2, rounding, integer overflow, money, decimal, NaN, precision, bigint, 2^53, cents, binary, epsilon, truncation, bits
see: os/text, rust/panics, ts/truthiness
docs: What every computer scientist should know about floating point https://docs.oracle.com/cd/E19957-01/806-3568/ncg_goldberg.html
docs: MDN: Number https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Number

- **Floats are binary fractions**, and 0.1 has no exact one. `0.1 + 0.2` is `0.30000000000000004`. That isn't a bug in your language.
- **Never use floats for money.** Whole cents, or a decimal type. Decide *when* you round and *who* gets the odd cent when you split a bill.
- **Don't compare floats with `==`.** Compare the distance.
- **`NaN` isn't equal to anything**, itself included. One of them poisons a whole sum, and breaks sorting.
- **Integers run over.** In Go and Java they wrap around silently. JavaScript numbers lose whole digits above 2^53, which is why large ids travel as text.
- **Sizes from outside can be anything.** Check `len > max` *before* you add, multiply or allocate.
- **Division of integers drops the rest**, and the result for negatives differs between languages. `-7 % 3` is `-1` in Go and JavaScript, and `2` in Python.
- 1 MB is 1,000,000 bytes, and 1 MiB is 1,048,576. Disks use the first one, memory the second.

## Queues and backpressure {#queues}
keys: backpressure, bounded queue, producer consumer, load shedding, throughput, little's law, buffer, worker pool, overload, rate limit, token bucket
see: data/queues, go/channels, net/timeouts
docs: Google SRE: Handling overload https://sre.google/sre-book/handling-overload/

When work arrives faster than you can finish it, a queue grows. **A queue doesn't fix overload, it hides it** until memory runs out or everybody has waited so long that they've left.

**So every queue needs a limit, and an answer to "what if it's full?"**

- **Wait:** the producer slows down. That's *backpressure*. Good inside one program.
- **Refuse:** a quick 429 or 503. Good at the edge. A fast "no" is better than a slow timeout.
- **Drop:** the oldest or the newest. Fine for metrics and video frames, never for payments.

**Little's Law:** things inside = arrival rate × time each one stays. 200 requests a second at 0.5 s each means 100 at any moment. That's how you find the number of workers and connections, on a napkin.

- Above roughly 80% busy, waiting times shoot up. Some idle time isn't waste, it's what keeps you fast.
- **Rate limits** protect others from one loud client. The *token bucket* is the usual kind: a steady refill, with room for a short burst.
- Two numbers to watch: how long the queue is, and **how old its oldest item is**. The second one is the honest one.

**In conversation:** "It's bounded. At capacity we shed load, so it fails fast instead of falling over."
