package queue

import (
	"context"
	"errors"
	"sync/atomic"
	"testing"
	"time"
)

func TestDrainWaitsForInflight(t *testing.T) {
	d := NewDrainer()
	var finished atomic.Int32
	for _, delay := range []time.Duration{30 * time.Millisecond, 60 * time.Millisecond} {
		if !d.Begin() {
			t.Fatal("Begin before Drain = false, want true")
		}
		go func() {
			time.Sleep(delay)
			finished.Add(1)
			d.End()
		}()
	}
	ctx, cancel := context.WithTimeout(context.Background(), time.Second)
	defer cancel()
	n, err := d.Drain(ctx)
	if n != 0 || err != nil {
		t.Fatalf("Drain = %d, %v; want 0, nil", n, err)
	}
	if got := finished.Load(); got != 2 {
		t.Fatalf("Drain returned with %d of 2 in-flight jobs finished: shutdown would cut them off", got)
	}
}

func TestDrainDeadline(t *testing.T) {
	d := NewDrainer()
	d.Begin() // a job that will not finish in time
	ctx, cancel := context.WithTimeout(context.Background(), 50*time.Millisecond)
	defer cancel()
	start := time.Now()
	n, err := d.Drain(ctx)
	if took := time.Since(start); took > 500*time.Millisecond {
		t.Fatalf("Drain ignored its deadline for %v", took)
	}
	if n != 1 || !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("Drain = %d, %v; want 1 abandoned and an error matching context.DeadlineExceeded", n, err)
	}
	d.End() // the straggler finishing late must not panic
}

func TestDrainDeadlineRacesEnd(t *testing.T) {
	d := NewDrainer()
	d.Begin()
	d.Begin()
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Millisecond)
	defer cancel()
	ended := make(chan struct{})
	go func() { // one job finishes just as the deadline fires
		<-ctx.Done()
		d.End()
		close(ended)
	}()
	n, err := d.Drain(ctx)
	<-ended
	if (n != 1 && n != 2) || !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("Drain = %d, %v; want 1 or 2 abandoned and context.DeadlineExceeded", n, err)
	}
}

func TestDrainAfterEarlyFinish(t *testing.T) {
	d := NewDrainer()
	d.Begin()
	d.End() // finished before any drain: must not count as "drained"
	d.Begin()
	ctx, cancel := context.WithTimeout(context.Background(), 50*time.Millisecond)
	defer cancel()
	if n, err := d.Drain(ctx); n != 1 || !errors.Is(err, context.DeadlineExceeded) {
		t.Fatalf("Drain = %d, %v; want 1 abandoned and context.DeadlineExceeded (the second job is still running)", n, err)
	}
}

func TestDrainRejectsNewWork(t *testing.T) {
	d := NewDrainer()
	called := false
	h := d.Wrap(func(context.Context, Job) error { called = true; return nil })
	if n, err := d.Drain(context.Background()); n != 0 || err != nil {
		t.Fatalf("Drain with nothing in flight = %d, %v; want 0, nil", n, err)
	}
	if err := h(context.Background(), Job{ID: "late"}); !errors.Is(err, ErrDraining) || called {
		t.Fatalf("handler after Drain: err=%v called=%v; want ErrDraining and not called", err, called)
	}
}

func TestDrainWithPool(t *testing.T) {
	d := NewDrainer()
	jobs := make(chan Job)
	started := make(chan struct{}, 1)
	var done atomic.Int32
	h := d.Wrap(func(ctx context.Context, j Job) error {
		started <- struct{}{}
		time.Sleep(40 * time.Millisecond)
		done.Add(1)
		return nil
	})
	go RunPool(context.Background(), 2, jobs, h)
	defer close(jobs)
	jobs <- Job{ID: "a"}
	<-started
	ctx, cancel := context.WithTimeout(context.Background(), time.Second)
	defer cancel()
	if n, err := d.Drain(ctx); n != 0 || err != nil || done.Load() != 1 {
		t.Fatalf("Drain = %d, %v with %d/1 done; want the in-flight pool job finished first", n, err, done.Load())
	}
}
