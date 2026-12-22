// Moves the start back to an old position that has already left the window.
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
	last := map[string]int{}
	best, left := 0, 0
	for i, x := range a {
		if p, ok := last[x]; ok {
			left = p + 1
		}
		last[x] = i
		best = max(best, i-left+1)
	}
	fmt.Println(best)
}
