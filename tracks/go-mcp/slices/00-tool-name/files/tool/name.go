// Package tool says what a tool is and keeps the list of them.
package tool

import "errors"

// ErrBadName is returned for a name that MCP clients may refuse.
var ErrBadName = errors.New("tool: bad name")

// MaxNameLen is the longest name the MCP spec recommends.
const MaxNameLen = 128

// ValidateName accepts 1 to MaxNameLen characters: letters, digits, '_', '-' and '.'.
func ValidateName(name string) error {
	// TODO: return ErrBadName when the name breaks a rule.
	return nil
}
