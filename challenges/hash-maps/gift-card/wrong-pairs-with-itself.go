// Fills the map first, so an item can pair with itself.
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
	for i, x := range a {
		if _, ok := first[x]; !ok {
			first[x] = i
		}
	}
	for j, x := range a {
		if i, ok := first[t-x]; ok && i <= j {
			fmt.Println(i+1, j+1)
			return
		}
	}
	fmt.Println("none")
}
