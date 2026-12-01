package queue

import (
	"testing"
	"time"
)

func newTestLeases(clock *time.Time) *Leases {
	l := NewLeases(30*time.Second, 3)
	l.now = func() time.Time { return *clock }
	return l
}

func TestLeaseHeartbeat(t *testing.T) {
	clock := time.Unix(0, 0)
	l := newTestLeases(&clock)
	l.Take(Job{ID: "a"})

	clock = clock.Add(20 * time.Second)
	if !l.Extend("a") {
		t.Fatal("Extend(a) = false, want true for a held lease")
	}
	clock = clock.Add(20 * time.Second) // 40s after Take, 20s after the heartbeat
	if re, dead := l.Expire(); len(re)+len(dead) != 0 {
		t.Fatalf("Expire() 20s after a heartbeat released %v (dead %v): a heartbeated job must stay invisible", re, dead)
	}

	clock = clock.Add(11 * time.Second) // 31s after the heartbeat
	re, dead := l.Expire()
	if len(re) != 1 || re[0].ID != "a" || re[0].Attempts != 1 || len(dead) != 0 {
		t.Fatalf("Expire() = %v, dead %v; want job a redelivered with Attempts 1", re, dead)
	}
	if l.Extend("a") {
		t.Fatal("Extend after expiry = true: a stale worker must learn it lost the lease")
	}
}

func TestLeaseAck(t *testing.T) {
	clock := time.Unix(0, 0)
	l := newTestLeases(&clock)
	l.Take(Job{ID: "a"})
	if !l.Ack("a") || l.Ack("a") {
		t.Fatal("Ack must succeed once for a held lease, then report false")
	}
	clock = clock.Add(time.Hour)
	if re, dead := l.Expire(); len(re)+len(dead) != 0 {
		t.Fatalf("an acked job was released again: %v / %v", re, dead)
	}
}

func TestLeaseDeadLetter(t *testing.T) {
	clock := time.Unix(0, 0)
	l := newTestLeases(&clock)
	j := Job{ID: "b"}
	for delivery := 1; delivery <= 3; delivery++ {
		l.Take(j)
		clock = clock.Add(31 * time.Second)
		re, dead := l.Expire()
		if delivery < 3 {
			if len(re) != 1 || len(dead) != 0 {
				t.Fatalf("delivery %d: re=%v dead=%v, want one redelivery", delivery, re, dead)
			}
			j = re[0]
			continue
		}
		if len(dead) != 1 || dead[0].Attempts != 3 || len(re) != 0 {
			t.Fatalf("delivery 3: re=%v dead=%v, want job b dead-lettered with Attempts 3", re, dead)
		}
	}
}
