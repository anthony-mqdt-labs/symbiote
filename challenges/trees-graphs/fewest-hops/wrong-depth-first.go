// Takes the newest service first, which finds a way but not the shortest.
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
	next := make([][]int, n+1)
	for i := range x {
		next[x[i]] = append(next[x[i]], y[i])
		next[y[i]] = append(next[y[i]], x[i])
	}
	dist := make([]int, n+1)
	for i := range dist {
		dist[i] = -1
	}
	dist[from] = 0
	stack := []int{from}
	for len(stack) > 0 {
		at := stack[len(stack)-1]
		stack = stack[:len(stack)-1]
		for _, v := range next[at] {
			if dist[v] < 0 {
				dist[v] = dist[at] + 1
				stack = append(stack, v)
			}
		}
	}
	fmt.Println(dist[to])
}
