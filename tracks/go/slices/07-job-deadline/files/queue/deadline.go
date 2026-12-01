package queue

import (
	"context"
	"errors"
	"time"
)

// ErrJobTimeout means the job's own deadline fired, not the caller's.
var ErrJobTimeout = errors.New("job: exceeded its deadline")

// ErrBadTimeout is returned for a per-job timeout that is zero or negative.
var ErrBadTimeout = errors.New("job: timeout must be positive")

// RunJob runs h with a per-job deadline of timeout, derived from ctx.
// Errors are precise:
//   - h fails on its own: that error, unchanged.
//   - the per-job deadline fired: matches both ErrJobTimeout and context.DeadlineExceeded.
//   - ctx was cancelled or hit its own deadline first: matches ctx.Err(), never ErrJobTimeout.
//   - timeout <= 0: ErrBadTimeout, and h is not called.
func RunJob(ctx context.Context, timeout time.Duration, h Handler, j Job) error {
	// TODO: reject a bad timeout, derive a per-job deadline, and tell its expiry
	// apart from the caller's.
	return h(ctx, j)
}
