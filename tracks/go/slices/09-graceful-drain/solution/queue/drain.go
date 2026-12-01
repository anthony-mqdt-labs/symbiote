package queue

import (
	"context"
	"errors"
	"fmt"
	"sync"
)

// ErrDraining is returned for work offered after Drain has started.
var ErrDraining = errors.New("queue: draining, not accepting jobs")

// Drainer counts in-flight jobs so shutdown can stop admitting work and then wait,
// up to a deadline, for what is already running.
type Drainer struct {
	mu       sync.Mutex
	draining bool
	inflight int
	idle     chan struct{} // closed once draining and nothing is in flight
}

// NewDrainer returns a Drainer that is admitting work.
func NewDrainer() *Drainer {
	return &Drainer{idle: make(chan struct{})}
}

// Begin admits one job. It returns false once Drain has started.
func (d *Drainer) Begin() bool {
	d.mu.Lock()
	defer d.mu.Unlock()
	if d.draining {
		return false
	}
	d.inflight++
	return true
}

// End marks one admitted job finished.
func (d *Drainer) End() {
	d.mu.Lock()
	defer d.mu.Unlock()
	d.inflight--
	if d.draining && d.inflight == 0 {
		close(d.idle)
	}
}

// Wrap returns a Handler that is admitted through d: it fails with ErrDraining once
// Drain has started, and counts as in flight while h runs.
func (d *Drainer) Wrap(h Handler) Handler {
	return func(ctx context.Context, j Job) error {
		if !d.Begin() {
			return ErrDraining
		}
		defer d.End()
		return h(ctx, j)
	}
}

// Drain stops admitting work and waits for every in-flight job to End.
// If ctx is done first it returns how many jobs were still in flight and an error
// wrapping ctx.Err().
func (d *Drainer) Drain(ctx context.Context) (abandoned int, err error) {
	d.mu.Lock()
	if !d.draining {
		d.draining = true
		if d.inflight == 0 {
			close(d.idle)
		}
	}
	d.mu.Unlock()
	select {
	case <-d.idle:
		return 0, nil
	case <-ctx.Done():
		d.mu.Lock()
		defer d.mu.Unlock()
		return d.inflight, fmt.Errorf("drain: %d jobs still in flight: %w", d.inflight, ctx.Err())
	}
}
