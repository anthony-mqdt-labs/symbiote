package events

import "errors"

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
	// TODO: compare e.Offset with c.Next before counting.
	if c.ByType == nil {
		c.ByType = make(map[string]int)
	}
	c.ByType[e.Type]++
	c.Next = e.Offset + 1
	return nil
}

// CatchUp applies every event from c.Next to the end of the log.
func (c *Counts) CatchUp(l *Log) error {
	// TODO: read in batches until ReadFrom returns none.
	return nil
}
