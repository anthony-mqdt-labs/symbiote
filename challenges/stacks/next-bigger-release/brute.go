package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	var n int
	fmt.Fscan(in, &n)
	a := make([]int, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	total := 0
	for i := range a {
		for j := i + 1; j < n; j++ {
			if a[j] > a[i] {
				total += j - i
				break
			}
		}
	}
	fmt.Println(total)
}
