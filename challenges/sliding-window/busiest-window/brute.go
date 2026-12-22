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
	for i := range a {
		count := 0
		for j := i; j < n && a[j] < a[i]+w; j++ {
			count++
		}
		best = max(best, count)
	}
	fmt.Println(best)
}
