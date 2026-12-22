// Assumes that a task always has a higher number than what it waits for.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n, m int
	fmt.Fscan(in, &n, &m)
	x, y := make([]int, m), make([]int, m)
	for i := range x {
		fmt.Fscan(in, &x[i])
	}
	for i := range y {
		fmt.Fscan(in, &y[i])
	}
	round := make([]int, n+1)
	best := 1
	next := make([][]int, n+1)
	for i := range x {
		next[x[i]] = append(next[x[i]], y[i])
	}
	for t := 1; t <= n; t++ {
		round[t] = max(round[t], 1)
		best = max(best, round[t])
		for _, v := range next[t] {
			round[v] = max(round[v], round[t]+1)
		}
	}
	fmt.Println(best)
}
