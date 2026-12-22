// Adds only the folders directly inside, not the ones deeper down.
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
	total := append([]int{}, size...)
	for i := 1; i < n; i++ {
		total[parent[i]] += size[i]
	}
	count := 0
	for _, t := range total {
		if t <= limit {
			count++
		}
	}
	fmt.Println(count)
}
