package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n int
	fmt.Fscan(in, &n)
	a := make([]string, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	best := 0
	for i := range a {
		seen := map[string]bool{}
		j := i
		for j < n && !seen[a[j]] {
			seen[a[j]] = true
			j++
		}
		best = max(best, j-i)
	}
	fmt.Println(best)
}
