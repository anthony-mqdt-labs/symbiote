// Settles only the newest waiting release, not every smaller one.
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
		if len(stack) > 0 && a[stack[len(stack)-1]] < x {
			total += i - stack[len(stack)-1]
			stack = stack[:len(stack)-1]
		}
		stack = append(stack, i)
	}
	fmt.Println(total)
}
