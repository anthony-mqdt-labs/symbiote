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
	total := make([]int, n)
	for i := range size {
		for p := i; p != -1; p = parent[p] {
			total[p] += size[i]
		}
	}
	count := 0
	for _, t := range total {
		if t <= limit {
			count++
		}
	}
	fmt.Println(count)
}
