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
	for j := range a {
		for i := 0; i < j; i++ {
			if a[i]+a[j] == t {
				fmt.Println(i+1, j+1)
				return
			}
		}
	}
	fmt.Println("none")
}
