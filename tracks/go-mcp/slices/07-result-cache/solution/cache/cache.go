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
	c.mu.Lock()
	defer c.mu.Unlock()
	el, ok := c.items[key]
	if !ok {
		return "", false
	}
	e := el.Value.(*entry)
	if !c.now().Before(e.expires) {
		c.remove(el)
		return "", false
	}
	c.order.MoveToFront(el)
	return e.value, true
}

// Set stores a value. When the cache is full, the least recently used one goes.
func (c *Cache) Set(key, value string) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if el, ok := c.items[key]; ok {
		c.remove(el)
	}
	c.items[key] = c.order.PushFront(&entry{key: key, value: value, expires: c.now().Add(c.ttl)})
	for c.order.Len() > c.max {
		c.remove(c.order.Back())
	}
}

// remove needs c.mu held.
func (c *Cache) remove(el *list.Element) {
	delete(c.items, el.Value.(*entry).key)
	c.order.Remove(el)
}
