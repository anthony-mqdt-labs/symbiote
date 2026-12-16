// Package run executes tools without letting them take the server down.
package run

import (
	"context"
	"errors"
	"time"
)

// ErrPanic reports a tool that panicked. (Lesson 04 uses it.)
var ErrPanic = errors.New("run: tool panicked")

// Func is the work of one tool call.
type Func func(ctx context.Context) (string, error)

// Runner runs at most a fixed number of Funcs at the same time.
type Runner struct {
	Timeout time.Duration // per call, 0 for none (lesson 04 uses it)
	slots   chan struct{} // holds one value per running Func
}

// New returns a Runner that runs at most limit Funcs at once.
func New(limit int) *Runner {
	return &Runner{slots: make(chan struct{}, max(limit, 1))}
}

// Do waits for a free slot, runs fn, and frees the slot. If ctx ends while it waits, it returns
// ctx.Err() and never runs fn.
func (r *Runner) Do(ctx context.Context, fn Func) (string, error) {
	select {
	case r.slots <- struct{}{}:
	case <-ctx.Done():
		return "", ctx.Err()
	}
	defer func() { <-r.slots }()
	return fn(ctx)
}
