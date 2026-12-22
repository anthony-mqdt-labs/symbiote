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
	done, left, rounds := make([]bool, n+1), n, 0
	for left > 0 {
		blocked := make([]bool, n+1)
		for i := range x {
			if !done[x[i]] {
				blocked[y[i]] = true
			}
		}
		ran := 0
		for t := 1; t <= n; t++ {
			if !done[t] && !blocked[t] {
				done[t] = true
				ran++
			}
		}
		if ran == 0 {
			fmt.Println("cycle")
			return
		}
		left -= ran
		rounds++
	}
	fmt.Println(rounds)
}
