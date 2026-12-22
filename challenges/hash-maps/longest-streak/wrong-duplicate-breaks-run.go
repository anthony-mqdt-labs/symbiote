// Sorts, then lets a repeated day end the run.
package main

import (
	"bufio"
	"fmt"
	"os"
	"sort"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n int
	fmt.Fscan(in, &n)
	a := make([]int, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	sort.Ints(a)
	best, run := 1, 1
	for i := 1; i < n; i++ {
		if a[i] == a[i-1]+1 {
			run++
		} else {
			run = 1
		}
		best = max(best, run)
	}
	fmt.Println(best)
}
