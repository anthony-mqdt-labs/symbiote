// Starts a new stretch at the record that breaks the budget.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n, b int
	fmt.Fscan(in, &n, &b)
	a := make([]int, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	best, run, total := 0, 0, 0
	for _, x := range a {
		total += x
		run++
		if total > b {
			total, run = x, 1
			if x > b {
				total, run = 0, 0
			}
		}
		best = max(best, run)
	}
	fmt.Println(best)
}
