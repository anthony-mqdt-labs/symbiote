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
	a := make([]int, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	set := map[int]bool{}
	for _, x := range a {
		set[x] = true
	}
	best := 0
	for _, x := range a {
		run := 1
		for set[x+run] {
			run++
		}
		best = max(best, run)
	}
	fmt.Println(best)
}
