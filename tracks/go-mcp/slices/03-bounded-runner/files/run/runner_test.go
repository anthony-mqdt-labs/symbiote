package run

import (
	"context"
	"errors"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

func TestRunnerLimit(t *testing.T) {
	const limit, calls = 3, 20
	r := New(limit)
	ctx, cancel := context.WithTimeout(context.Background(), 3*time.Second)
	defer cancel()
	var now, peak, ran atomic.Int32
	var wg sync.WaitGroup
	for range calls {
		wg.Go(func() {
			_, _ = r.Do(ctx, func(context.Context) (string, error) {
				ran.Add(1)
				n := now.Add(1)
				defer now.Add(-1)
				for p := peak.Load(); n > p && !peak.CompareAndSwap(p, n); p = peak.Load() {
				}
				time.Sleep(10 * time.Millisecond)
				return "", errors.New("a failing call must free its slot too")
			})
		})
	}
	wg.Wait()
	if n := ran.Load(); n != calls {
		t.Fatalf("only %d of %d calls ever ran (is every slot given back?)", n, calls)
	}
	if p := peak.Load(); p != limit {
		t.Fatalf("%d calls ran at once, want %d", p, limit)
	}
}

func TestRunnerGivesUpWaiting(t *testing.T) {
	r := New(1)
	started, release := make(chan struct{}), make(chan struct{})
	var wg sync.WaitGroup
	wg.Go(func() {
		_, _ = r.Do(context.Background(), func(context.Context) (string, error) {
			close(started)
			<-release
			return "", nil
		})
	})
	defer wg.Wait()
	defer close(release)
	<-started

	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Millisecond)
	defer cancel()
	ran := false
	_, err := r.Do(ctx, func(context.Context) (string, error) {
		ran = true
		return "", nil
	})
	if ran || !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("Do with no free slot: ran=%v err=%v, want ran=false and context.DeadlineExceeded", ran, err)
	}
}
