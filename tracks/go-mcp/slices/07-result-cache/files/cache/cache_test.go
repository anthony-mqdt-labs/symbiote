package cache

import (
	"fmt"
	"sync"
	"testing"
	"time"
)

func TestCacheHitAndReplace(t *testing.T) {
	c := New(2, time.Minute)
	c.Set("a", "1")
	c.Set("a", "2")
	if v, ok := c.Get("a"); !ok || v != "2" {
		t.Fatalf("Get(a) = %q, %v, want 2, true", v, ok)
	}
	if _, ok := c.Get("b"); ok {
		t.Fatal("Get(b) found a value nobody stored")
	}
}

func TestCacheExpires(t *testing.T) {
	c := New(2, time.Minute)
	clock := time.Unix(1000, 0)
	c.now = func() time.Time { return clock }
	c.Set("a", "1")
	clock = clock.Add(59 * time.Second)
	if _, ok := c.Get("a"); !ok {
		t.Fatal("a is gone after 59s, want it kept for a minute")
	}
	clock = clock.Add(time.Second) // reading a value does not extend its life
	if v, ok := c.Get("a"); ok {
		t.Fatalf("Get(a) = %q after a minute, want it expired", v)
	}
	if len(c.items) != 0 || c.order.Len() != 0 {
		t.Fatalf("an expired value is still held (%d items, %d in order)", len(c.items), c.order.Len())
	}
}

func TestCacheEvictsLeastRecentlyUsed(t *testing.T) {
	c := New(2, time.Minute)
	c.Set("a", "1")
	c.Set("b", "2")
	c.Get("a") // now b is the one unused for longest
	c.Set("c", "3")
	if _, ok := c.Get("b"); ok {
		t.Fatal("b is still here, want it evicted")
	}
	for _, k := range []string{"a", "c"} {
		if _, ok := c.Get(k); !ok {
			t.Fatalf("%s was evicted, want b to go", k)
		}
	}
}

// Run with -race: without the mutex this is a data race, even if the numbers look right.
func TestCacheManyGoroutines(t *testing.T) {
	c := New(8, time.Minute)
	var wg sync.WaitGroup
	for i := range 8 {
		wg.Go(func() {
			for j := range 200 {
				k := fmt.Sprint((i + j) % 12)
				c.Set(k, k)
				if v, ok := c.Get(k); ok && v != k {
					t.Errorf("Get(%s) = %s", k, v)
				}
			}
		})
	}
	wg.Wait()
	if len(c.items) != 8 || c.order.Len() != 8 {
		t.Fatalf("%d items, %d in order, want 8 of each", len(c.items), c.order.Len())
	}
}
