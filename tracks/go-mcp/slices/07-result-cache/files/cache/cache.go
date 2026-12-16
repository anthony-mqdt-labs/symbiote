// Package cache remembers tool results for a short time.
package cache

import (
	"container/list"
	"sync"
	"time"
)

// Cache keeps at most max results, each for ttl. It is safe to use from many goroutines.
type Cache struct {
	max int
	ttl time.Duration
	now func() time.Time // the clock; tests replace it

	mu    sync.Mutex
	items map[string]*list.Element // key → its element in order
	order *list.List               // *entry values, most recently used first
}

type entry struct {
	key, value string
	expires    time.Time
}

func New(max int, ttl time.Duration) *Cache {
	return &Cache{max: max, ttl: ttl, now: time.Now, items: make(map[string]*list.Element), order: list.New()}
}

// Get returns a value that has not expired, and marks it as just used.
func (c *Cache) Get(key string) (string, bool) {
	// TODO: look in items, drop it if it expired, else move it to the front.
	return "", false
}

// Set stores a value. When the cache is full, the least recently used one goes.
func (c *Cache) Set(key, value string) {
	// TODO: replace or add at the front, then remove from the back while over max.
}
