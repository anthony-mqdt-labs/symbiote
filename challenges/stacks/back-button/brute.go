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
	pages, at := []string{"home"}, 0
	for ; n > 0; n-- {
		var cmd, page string
		fmt.Fscan(in, &cmd)
		switch cmd {
		case "visit":
			fmt.Fscan(in, &page)
			pages = append(pages[:at+1:at+1], page)
			at++
		case "back":
			at = max(0, at-1)
		case "forward":
			at = min(len(pages)-1, at+1)
		}
	}
	fmt.Println(pages[at])
}
