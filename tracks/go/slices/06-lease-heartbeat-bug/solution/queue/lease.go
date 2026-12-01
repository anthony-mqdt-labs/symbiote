package queue

import (
	"sync"
	"time"
)

// Leases tracks jobs handed to workers. A leased job is invisible to other workers until
// it is acked or its visibility timeout passes. A worker heartbeats with Extend to keep it.
type Leases struct {
	mu          sync.Mutex
	held        map[string]lease
	timeout     time.Duration
	maxAttempts int
	now         func() time.Time
}

type lease struct {
	job      Job
	deadline time.Time
}

// NewLeases returns a tracker whose leases last timeout and whose jobs are
// dead-lettered after maxAttempts deliveries.
func NewLeases(timeout time.Duration, maxAttempts int) *Leases {
	return &Leases{held: map[string]lease{}, timeout: timeout, maxAttempts: maxAttempts, now: time.Now}
}

// Take leases j to a worker until now+timeout.
func (l *Leases) Take(j Job) {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.held[j.ID] = lease{job: j, deadline: l.now().Add(l.timeout)}
}

// Ack completes a held lease. False means the lease is gone: it expired and the job was
// handed out again, so the caller's result is not the only one.
func (l *Leases) Ack(id string) bool {
	l.mu.Lock()
	defer l.mu.Unlock()
	if _, ok := l.held[id]; !ok {
		return false
	}
	delete(l.held, id)
	return true
}

// Extend is a worker heartbeat: it pushes a held lease's deadline to now+timeout.
// False means the lease is gone and the worker should stop.
func (l *Leases) Extend(id string) bool {
	l.mu.Lock()
	defer l.mu.Unlock()
	ls, ok := l.held[id]
	if !ok {
		return false
	}
	ls.deadline = l.now().Add(l.timeout)
	l.held[id] = ls
	return true
}

// Expire releases every lease past its deadline. Each released job counts one more attempt:
// it is redelivered, or dead-lettered once it has used maxAttempts.
func (l *Leases) Expire() (redeliver, dead []Job) {
	l.mu.Lock()
	defer l.mu.Unlock()
	now := l.now()
	for id, ls := range l.held {
		if now.Before(ls.deadline) {
			continue
		}
		delete(l.held, id)
		ls.job.Attempts++
		if ls.job.Attempts >= l.maxAttempts {
			dead = append(dead, ls.job)
		} else {
			redeliver = append(redeliver, ls.job)
		}
	}
	return redeliver, dead
}
