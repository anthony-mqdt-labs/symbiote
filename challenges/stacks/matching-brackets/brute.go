package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

// For each bracket, walk to its partner by counting depth. No stack.
func isOpen(c byte) bool  { return strings.IndexByte("([{", c) >= 0 }
func isClose(c byte) bool { return strings.IndexByte(")]}", c) >= 0 }

func main() {
	in := bufio.NewReader(os.Stdin)
	line, _ := in.ReadString('\n')
	line = strings.TrimRight(line, "\n")
	for i := 0; i < len(line); i++ {
		if !isClose(line[i]) {
			continue
		}
		depth, j := 1, i-1
		for ; j >= 0; j-- {
			if isClose(line[j]) {
				depth++
			} else if isOpen(line[j]) {
				depth--
				if depth == 0 {
					break
				}
			}
		}
		if j < 0 || strings.IndexByte("([{", line[j]) != strings.IndexByte(")]}", line[i]) {
			fmt.Println(i + 1)
			return
		}
	}
	for i := 0; i < len(line); i++ {
		if !isOpen(line[i]) {
			continue
		}
		depth := 0
		for j := i; j < len(line); j++ {
			if isOpen(line[j]) {
				depth++
			} else if isClose(line[j]) {
				depth--
				if depth == 0 {
					break
				}
			}
		}
		if depth > 0 {
			fmt.Println(i + 1)
			return
		}
	}
	fmt.Println("ok")
}
