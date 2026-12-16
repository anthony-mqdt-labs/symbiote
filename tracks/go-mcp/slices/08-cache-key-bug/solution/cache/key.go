package cache

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
)

// Request is everything a tool's result can depend on.
type Request struct {
	User    string
	Tool    string
	Version string // of the tool: a new version must not serve old results
	Args    string
}

// Key returns the cache key of a request. Two requests share a key only if they may share a
// result.
func Key(r Request) string {
	h := sha256.New()
	for _, part := range []string{r.User, r.Tool, r.Version, r.Args} {
		// The length keeps "ab"+"c" apart from "a"+"bc".
		fmt.Fprintf(h, "%d:%s", len(part), part)
	}
	return hex.EncodeToString(h.Sum(nil))
}
