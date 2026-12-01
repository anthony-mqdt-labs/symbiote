package queue

import (
	"context"
	"errors"
	"testing"
	"time"
)

func TestRunJob(t *testing.T) {
	errHandler := errors.New("handler failed")
	// waitForCtx behaves like a well-mannered slow job: it stops as soon as ctx is done.
	waitForCtx := func(ctx context.Context, j Job) error {
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(2 * time.Second):
			return nil
		}
	}
	background := func() (context.Context, context.CancelFunc) { return context.Background(), func() {} }

	tests := []struct {
		name    string
		parent  func() (context.Context, context.CancelFunc)
		timeout time.Duration
		h       Handler
		wantIs  []error // every one must match; empty means want nil
		wantNot []error // none may match
	}{
		{"success", background, time.Second,
			func(context.Context, Job) error { return nil }, nil, nil},
		{"handler error passes through", background, time.Second,
			func(context.Context, Job) error { return errHandler }, []error{errHandler}, []error{ErrJobTimeout}},
		{"job deadline fires", background, 30 * time.Millisecond,
			waitForCtx, []error{ErrJobTimeout, context.DeadlineExceeded}, nil},
		{"caller cancelled first", func() (context.Context, context.CancelFunc) {
			ctx, cancel := context.WithCancel(context.Background())
			cancel()
			return ctx, cancel
		}, time.Second, waitForCtx, []error{context.Canceled}, []error{ErrJobTimeout}},
		{"caller deadline sooner than job deadline", func() (context.Context, context.CancelFunc) {
			return context.WithTimeout(context.Background(), 20*time.Millisecond)
		}, time.Second, waitForCtx, []error{context.DeadlineExceeded}, []error{ErrJobTimeout}},
		{"zero timeout rejected", background, 0,
			func(context.Context, Job) error { return errors.New("handler must not run") }, []error{ErrBadTimeout}, nil},
		{"negative timeout rejected", background, -time.Second,
			func(context.Context, Job) error { return errors.New("handler must not run") }, []error{ErrBadTimeout}, nil},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			ctx, cancel := tc.parent()
			defer cancel()
			start := time.Now()
			err := RunJob(ctx, tc.timeout, tc.h, Job{ID: "j"})
			if took := time.Since(start); took > time.Second {
				t.Fatalf("RunJob took %v: the per-job deadline was not enforced", took)
			}
			if len(tc.wantIs) == 0 && err != nil {
				t.Fatalf("err = %v, want nil", err)
			}
			for _, want := range tc.wantIs {
				if !errors.Is(err, want) {
					t.Errorf("err = %v, want it to match %q", err, want)
				}
			}
			for _, not := range tc.wantNot {
				if errors.Is(err, not) {
					t.Errorf("err = %v must not match %q", err, not)
				}
			}
		})
	}
}
