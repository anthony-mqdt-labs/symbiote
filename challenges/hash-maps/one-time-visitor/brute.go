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
	for i := range a {
		once := true
		for j := range a {
			if i != j && a[i] == a[j] {
				once = false
			}
		}
		if once {
			fmt.Println(a[i])
			return
		}
	}
	fmt.Println("none")
}
