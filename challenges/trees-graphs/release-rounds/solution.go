package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n, m int
	fmt.Fscan(in, &n, &m)
	x, y := make([]int, m), make([]int, m)
	for i := range x {
		fmt.Fscan(in, &x[i])
	}
	for i := range y {
		fmt.Fscan(in, &y[i])
	}
	next, waits := make([][]int, n+1), make([]int, n+1)
	for i := range x {
		next[x[i]] = append(next[x[i]], y[i])
		waits[y[i]]++
	}
	var ready []int
	for t := 1; t <= n; t++ {
		if waits[t] == 0 {
			ready = append(ready, t)
		}
	}
	rounds, done := 0, 0
	for len(ready) > 0 {
		rounds++
		done += len(ready)
		var then []int
		for _, t := range ready {
			for _, v := range next[t] {
				waits[v]--
				if waits[v] == 0 {
					then = append(then, v)
				}
			}
		}
		ready = then
	}
	if done < n {
		fmt.Println("cycle")
		return
	}
	fmt.Println(rounds)
}
