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
	for i := n - 1; i > 0; i-- {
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
