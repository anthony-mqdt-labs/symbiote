// Package tool says what a tool is and keeps the list of them.
package tool

import "errors"

// ErrBadName is returned for a name that MCP clients may refuse.
var ErrBadName = errors.New("tool: bad name")

// MaxNameLen is the longest name the MCP spec recommends.
const MaxNameLen = 128

// ValidateName accepts 1 to MaxNameLen characters: letters, digits, '_', '-' and '.'.
func ValidateName(name string) error {
	if name == "" || len(name) > MaxNameLen {
		return ErrBadName
	}
	for _, r := range name {
		switch {
		case r >= 'a' && r <= 'z', r >= 'A' && r <= 'Z', r >= '0' && r <= '9':
		case r == '_', r == '-', r == '.':
		default:
			return ErrBadName
		}
	}
	return nil
}
