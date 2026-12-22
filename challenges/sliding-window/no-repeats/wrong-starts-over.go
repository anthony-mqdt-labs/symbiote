// Empties the whole window on a repeat.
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
	seen := map[string]bool{}
	best := 0
	for _, x := range a {
		if seen[x] {
			seen = map[string]bool{}
		}
		seen[x] = true
		best = max(best, len(seen))
	}
	fmt.Println(best)
}
