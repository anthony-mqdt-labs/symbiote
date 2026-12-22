**Use it when** the newest open thing must be dealt with first: nested brackets, undo, function calls, "the last one still waiting".

**The usual shape.** Push what is unfinished. When something can finish it, pop:

```
stack = []
for x in items:
    while stack and x settles stack.top:
        pop, and record the answer for it
    push x
```

**Monotonic stack.** If you pop everything smaller before you push, the stack stays sorted. Then "the next bigger one" for every item falls out of one pass.

**Cost.** O(n): each item is pushed once and popped at most once, whatever the inner loop looks like.

**Common mistakes**

- Popping an empty stack. Decide what that means before you write the loop.
- Forgetting what is still on the stack at the end.
- Counting instead of stacking. `([)]` has the right counts and is still wrong.

**Say it well:** "Each item is pushed and popped at most once, so the nested loop is still linear."
