// Walks from the root down, so a total is passed on before it is complete.
package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n, limit int
	fmt.Fscan(in, &n, &limit)
	parent, size := make([]int, n), make([]int, n)
	for i := range parent {
		fmt.Fscan(in, &parent[i])
	}
	for i := range size {
		fmt.Fscan(in, &size[i])
	}
	total := size
	for i := 1; i < n; i++ {
		total[parent[i]] += total[i]
	}
	count := 0
	for _, t := range total {
		if t <= limit {
			count++
		}
	}
	fmt.Println(count)
}
