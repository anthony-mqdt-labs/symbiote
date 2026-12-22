// Adds on the first sight and removes on the second, so three visits look like one.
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
	odd := map[string]bool{}
	for _, x := range a {
		odd[x] = !odd[x]
	}
	for _, x := range a {
		if odd[x] {
			fmt.Println(x)
			return
		}
	}
	fmt.Println("none")
}
