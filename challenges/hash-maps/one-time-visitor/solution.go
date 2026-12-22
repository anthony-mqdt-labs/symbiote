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
	a := make([]string, n)
	for i := range a {
		fmt.Fscan(in, &a[i])
	}
	count := map[string]int{}
	for _, x := range a {
		count[x]++
	}
	for _, x := range a {
		if count[x] == 1 {
			fmt.Println(x)
			return
		}
	}
	fmt.Println("none")
}
