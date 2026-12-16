package events

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
)

func open(t *testing.T, path string) *Log {
	t.Helper()
	l, err := Open(path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = l.Close() })
	return l
}

func add(t *testing.T, l *Log, kind string, n int) {
	t.Helper()
	for range n {
		if _, err := l.Append(kind, "lookup"); err != nil {
			t.Fatal(err)
		}
	}
}

func TestCountsApplyTwice(t *testing.T) {
	var c Counts
	first, second := Event{Offset: 0, Type: "tool.completed"}, Event{Offset: 1, Type: "tool.completed"}
	for _, e := range []Event{first, second, first, second} {
		if err := c.Apply(e); err != nil {
			t.Fatalf("Apply(offset %d) = %v", e.Offset, err)
		}
	}
	if c.ByType["tool.completed"] != 2 || c.Next != 2 {
		t.Fatalf("2 events, each delivered twice: counted %d, Next %d, want 2 and 2", c.ByType["tool.completed"], c.Next)
	}
	if err := c.Apply(Event{Offset: 5, Type: "tool.completed"}); !errors.Is(err, ErrGap) || c.Next != 2 {
		t.Fatalf("Apply(offset 5) when 2 is next = %v, Next %d, want ErrGap and no change", err, c.Next)
	}
}

func TestCountsCatchUpAfterRestart(t *testing.T) {
	path := filepath.Join(t.TempDir(), "events.jsonl")
	l := open(t, path)
	add(t, l, "tool.completed", 250)
	var c Counts
	if err := c.CatchUp(l); err != nil {
		t.Fatal(err)
	}
	if c.ByType["tool.completed"] != 250 {
		t.Fatalf("counted %d of 250 events (only one batch?)", c.ByType["tool.completed"])
	}

	// The server dies in the middle of a write, and starts again.
	_ = l.Close()
	f, _ := os.OpenFile(path, os.O_APPEND|os.O_WRONLY, 0)
	_, _ = f.WriteString(`{"offset":250,"ty`)
	_ = f.Close()
	l = open(t, path)
	add(t, l, "tool.failed", 2)
	if err := c.CatchUp(l); err != nil {
		t.Fatalf("CatchUp after a restart: %v", err)
	}
	if c.ByType["tool.completed"] != 250 || c.ByType["tool.failed"] != 2 || c.Next != 252 {
		t.Fatalf("after a restart: %v, Next %d, want 250 completed, 2 failed, Next 252", c.ByType, c.Next)
	}
}
