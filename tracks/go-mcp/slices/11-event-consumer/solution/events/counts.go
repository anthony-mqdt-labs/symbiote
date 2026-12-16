package events

import (
	"errors"
	"fmt"
)

// ErrGap reports an event that came too early: one before it is missing.
var ErrGap = errors.New("events: missing event")

// Counts is a reader of the log: how many events of each type it has seen. Save it as one value,
// so the numbers and the position always belong together.
type Counts struct {
	Next   int64          // offset of the first event not counted yet
	ByType map[string]int // event type → how many
}

// Apply counts one event. Delivery is at least once, so the same event can come again: counting
// it twice would be wrong, and so would skipping one (ErrGap).
func (c *Counts) Apply(e Event) error {
	if e.Offset < c.Next {
		return nil // counted already
	}
	if e.Offset > c.Next {
		return fmt.Errorf("%w: got offset %d, want %d", ErrGap, e.Offset, c.Next)
	}
	if c.ByType == nil {
		c.ByType = make(map[string]int)
	}
	c.ByType[e.Type]++
	c.Next++
	return nil
}

// CatchUp applies every event from c.Next to the end of the log.
func (c *Counts) CatchUp(l *Log) error {
	for {
		batch, err := l.ReadFrom(c.Next, 100)
		if err != nil || len(batch) == 0 {
			return err
		}
		for _, e := range batch {
			if err := c.Apply(e); err != nil {
				return err
			}
		}
	}
}
