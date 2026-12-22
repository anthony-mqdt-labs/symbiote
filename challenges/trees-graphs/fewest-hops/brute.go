package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n, m, from, to int
	fmt.Fscan(in, &n, &m, &from, &to)
	x, y := make([]int, m), make([]int, m)
	for i := range x {
		fmt.Fscan(in, &x[i])
	}
	for i := range y {
		fmt.Fscan(in, &y[i])
	}
	dist := make([]int, n+1)
	for i := range dist {
		dist[i] = -1
	}
	dist[from] = 0
	// Shorten distances over every link until nothing changes.
	for changed := true; changed; {
		changed = false
		for i := range x {
			for _, e := range [][2]int{{x[i], y[i]}, {y[i], x[i]}} {
				if d := dist[e[0]]; d >= 0 && (dist[e[1]] < 0 || d+1 < dist[e[1]]) {
					dist[e[1]] = d + 1
					changed = true
				}
			}
		}
	}
	fmt.Println(dist[to])
}
