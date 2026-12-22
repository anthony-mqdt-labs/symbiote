// Only checks that the id does not come again later, not that it came before.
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
	last := map[string]int{}
	for i, x := range a {
		last[x] = i
	}
	for i, x := range a {
		if last[x] == i {
			fmt.Println(x)
			return
		}
	}
	fmt.Println("none")
}
