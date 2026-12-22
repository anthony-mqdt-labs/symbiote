// Never looks at what is still open at the end.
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
	var stack []byte
	for i := 0; i < len(line); i++ {
		switch c := line[i]; c {
		case '(', '[', '{':
			stack = append(stack, c)
		case ')', ']', '}':
			if len(stack) == 0 || stack[len(stack)-1] != pair[c] {
				fmt.Println(i + 1)
				return
			}
			stack = stack[:len(stack)-1]
		}
	}
	fmt.Println("ok")
}
