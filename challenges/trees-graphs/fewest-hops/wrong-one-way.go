// Follows each link in one direction only.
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
	}
	dist := make([]int, n+1)
	for i := range dist {
		dist[i] = -1
	}
	dist[from] = 0
	queue := []int{from}
	for len(queue) > 0 {
		at := queue[0]
		queue = queue[1:]
		for _, v := range next[at] {
			if dist[v] < 0 {
				dist[v] = dist[at] + 1
				queue = append(queue, v)
			}
		}
	}
	fmt.Println(dist[to])
}
