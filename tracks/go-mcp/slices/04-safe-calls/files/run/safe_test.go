package run

import (
	"context"
	"errors"
	"testing"
	"time"
)

func TestSafeTimeout(t *testing.T) {
	r := New(1)
	r.Timeout = 20 * time.Millisecond
	_, err := r.Do(context.Background(), func(ctx context.Context) (string, error) {
		select {
		case <-ctx.Done():
			return "", ctx.Err()
		case <-time.After(time.Second):
			return "nobody stopped me", nil
		}
	})
	if !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("slow call error = %v, want context.DeadlineExceeded after Timeout", err)
	}
}

func TestSafePanic(t *testing.T) {
	r := New(1)
	call := func(fn Func) (out string, err error) {
		defer func() {
			if p := recover(); p != nil {
				t.Fatalf("the panic got out of Do: %v (in a server, every caller goes down with it)", p)
			}
		}()
		return r.Do(context.Background(), fn)
	}
	_, err := call(func(context.Context) (string, error) { panic("index out of range") })
	if !errors.Is(err, ErrPanic) {
		t.Fatalf("error after a panic = %v, want ErrPanic", err)
	}

	// The only slot must be free again.
	ctx, cancel := context.WithTimeout(context.Background(), time.Second)
	defer cancel()
	out, err := r.Do(ctx, func(context.Context) (string, error) { return "ok", nil })
	if out != "ok" || err != nil {
		t.Fatalf("next call = %q, %v, want ok (was the slot lost?)", out, err)
	}
}
