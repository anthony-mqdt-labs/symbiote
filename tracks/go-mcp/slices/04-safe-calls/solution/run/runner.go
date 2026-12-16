// Package run executes tools without letting them take the server down.
package run

import (
	"context"
	"errors"
	"fmt"
	"time"
)

// ErrPanic reports a tool that panicked.
var ErrPanic = errors.New("run: tool panicked")

// Func is the work of one tool call.
type Func func(ctx context.Context) (string, error)

// Runner runs at most a fixed number of Funcs at the same time.
type Runner struct {
	Timeout time.Duration // per call, 0 for none
	slots   chan struct{} // holds one value per running Func
}

// New returns a Runner that runs at most limit Funcs at once.
func New(limit int) *Runner {
	return &Runner{slots: make(chan struct{}, max(limit, 1))}
}

// Do waits for a free slot, runs fn, and frees the slot. If ctx ends while it waits, it returns
// ctx.Err() and never runs fn. A panic in fn comes back as ErrPanic.
func (r *Runner) Do(ctx context.Context, fn Func) (out string, err error) {
	select {
	case r.slots <- struct{}{}:
	case <-ctx.Done():
		return "", ctx.Err()
	}
	defer func() { <-r.slots }()
	defer func() {
		if p := recover(); p != nil {
			out, err = "", fmt.Errorf("%w: %v", ErrPanic, p)
		}
	}()
	if r.Timeout > 0 {
		var cancel context.CancelFunc
		ctx, cancel = context.WithTimeout(ctx, r.Timeout)
		defer cancel()
	}
	return fn(ctx)
}
