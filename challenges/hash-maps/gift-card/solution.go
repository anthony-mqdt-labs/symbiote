package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n, t int
	fmt.Fscan(in, &n, &t)
	a := make([]int, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	first := map[int]int{}
	for j, x := range a {
		if i, ok := first[t-x]; ok {
			fmt.Println(i+1, j+1)
			return
		}
		if _, ok := first[x]; !ok {
			first[x] = j
		}
	}
	fmt.Println("none")
}
