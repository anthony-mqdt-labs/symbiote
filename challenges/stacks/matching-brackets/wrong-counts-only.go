// Keeps one count per kind of bracket, so the order between kinds is never checked.
package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	line, _ := in.ReadString('\n')
	line = strings.TrimRight(line, "\n")
	open := map[int][]int{}
	for i := 0; i < len(line); i++ {
		if k := strings.IndexByte("([{", line[i]); k >= 0 {
			open[k] = append(open[k], i)
		}
		if k := strings.IndexByte(")]}", line[i]); k >= 0 {
			if len(open[k]) == 0 {
				fmt.Println(i + 1)
				return
			}
			open[k] = open[k][:len(open[k])-1]
		}
	}
	first := len(line)
	for _, o := range open {
		if len(o) > 0 {
			first = min(first, o[0])
		}
	}
	if first < len(line) {
		fmt.Println(first + 1)
		return
	}
	fmt.Println("ok")
}
