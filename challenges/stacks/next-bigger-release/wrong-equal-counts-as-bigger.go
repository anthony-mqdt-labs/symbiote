// Treats an equal size as bigger.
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
	var stack []int
	for i, x := range a {
		for len(stack) > 0 && a[stack[len(stack)-1]] <= x {
			total += i - stack[len(stack)-1]
			stack = stack[:len(stack)-1]
		}
		stack = append(stack, i)
	}
	fmt.Println(total)
}
