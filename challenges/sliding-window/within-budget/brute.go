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
	best := 0
	for i := range a {
		total := 0
		for j := i; j < n; j++ {
			total += a[j]
			if total <= b {
				best = max(best, j-i+1)
			}
		}
	}
	fmt.Println(best)
}
