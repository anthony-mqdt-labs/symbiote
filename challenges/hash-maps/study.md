**Use it when** you keep asking "have I seen this?" or "how many of these?" A map answers in about one step, so a scan inside a scan becomes a single pass.

**The usual shape.** Walk once. Ask the map about what came before, then add the current item:

```
seen = {}
for i, x in items:
    if want(x) in seen: answer
    seen[x] = i
```

**Cost.** O(n) time, O(n) memory. Say the memory out loud: it is the price of the speed.

**Common mistakes**

- Adding the item before asking, so it matches itself.
- Overwriting an entry when the first one was needed, or the other way round.
- Relying on the order of the map. Go shuffles it on purpose.

**Say it well:** "I trade O(n) memory for one pass; the map holds what I have already seen."
