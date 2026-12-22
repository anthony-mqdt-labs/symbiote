**Use it when** things point at other things: folders, imports, services that call services, tasks that wait for tasks.

**First question:** a tree (one way to reach each node) or a graph (several ways, maybe loops)? In a graph, always mark what you have visited.

**Breadth-first search** visits in rings: everything 1 step away, then 2. In a graph without weights, the first time you reach a node is by a shortest path:

```
queue = [start]; dist[start] = 0
while queue:
    x = queue.pop_front()
    for y in next_to[x]:
        if y not in dist:
            dist[y] = dist[x] + 1; queue.push(y)
```

**Order with dependencies.** Count what each task waits for, start with those at zero, and lower the counts as tasks finish. If some never reach zero, there is a loop.

**Cost.** O(nodes + edges).

**Common mistakes**

- Marking a node when it leaves the queue instead of when it enters, so it is queued many times.
- Depth-first search for a shortest path. It finds *a* path.
- Recursion on a chain of 100,000 nodes.

**Say it well:** "Every edge has the same cost, so breadth-first search gives the shortest path."
