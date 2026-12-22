**Use it when** the question is about a **stretch of neighbours**: the longest, shortest or fullest run that keeps some rule.

**The usual shape.** The right end moves one step at a time. The left end follows only when the rule breaks:

```
left = 0
for right in 0..n:
    add(items[right])
    while rule is broken:
        remove(items[left]); left += 1
    best = max(best, right - left + 1)
```

**Cost.** O(n). It looks like two loops, but `left` only moves forward, so each item enters once and leaves once.

**Check before you use it.** Making the window longer must only ever push it towards breaking the rule. With negative numbers a sum doesn't behave like that, and the window fails.

**Common mistakes**

- Moving `left` backwards.
- Throwing the whole window away when only its first items had to go.
- `<` or `<=` at the edge. Try a window that fits exactly.

**Say it well:** "Both ends only move forward, so the work is linear."
