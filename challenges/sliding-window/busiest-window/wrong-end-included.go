// Counts the end of the span as inside it.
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
	best, left := 0, 0
	for right := range a {
		for a[right]-a[left] > w {
			left++
		}
		best = max(best, right-left+1)
	}
	fmt.Println(best)
}
