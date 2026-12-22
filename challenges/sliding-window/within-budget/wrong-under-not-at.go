// Rejects a stretch that costs exactly the budget.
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
	best, left, total := 0, 0, 0
	for right, x := range a {
		total += x
		for left <= right && total >= b {
			total -= a[left]
			left++
		}
		best = max(best, right-left+1)
	}
	fmt.Println(best)
}
