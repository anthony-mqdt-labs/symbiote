// A visit does not clear the forward history.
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
	page := "home"
	var back, forward []string
	for ; n > 0; n-- {
		var cmd string
		fmt.Fscan(in, &cmd)
		switch cmd {
		case "visit":
			back = append(back, page)
			fmt.Fscan(in, &page)
		case "back":
			if k := len(back); k > 0 {
				forward = append(forward, page)
				page, back = back[k-1], back[:k-1]
			}
		case "forward":
			if k := len(forward); k > 0 {
				back = append(back, page)
				page, forward = forward[k-1], forward[:k-1]
			}
		}
	}
	fmt.Println(page)
}
