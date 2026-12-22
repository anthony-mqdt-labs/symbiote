// Counts per fixed block of time, so a burst across a border is split.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n, w int
	fmt.Fscan(in, &n, &w)
	a := make([]int, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	best := 0
	count := map[int]int{}
	for _, t := range a {
		count[t/w]++
		best = max(best, count[t/w])
	}
	fmt.Println(best)
}
