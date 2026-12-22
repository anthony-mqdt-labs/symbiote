package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

var pair = map[byte]byte{')': '(', ']': '[', '}': '{'}

func main() {
	in := bufio.NewReader(os.Stdin)
	line, _ := in.ReadString('\n')
	line = strings.TrimRight(line, "\n")
	var stack []int
	for i := 0; i < len(line); i++ {
		switch c := line[i]; c {
		case '(', '[', '{':
			stack = append(stack, i)
		case ')', ']', '}':
			if len(stack) == 0 || line[stack[len(stack)-1]] != pair[c] {
				fmt.Println(i + 1)
				return
			}
			stack = stack[:len(stack)-1]
		}
	}
	if len(stack) > 0 {
		fmt.Println(stack[0] + 1)
		return
	}
	fmt.Println("ok")
}
