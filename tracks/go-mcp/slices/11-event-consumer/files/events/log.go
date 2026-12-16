// Package events records what the server did, in order, and lets readers catch up later.
package events

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"sync"
)

// Event is one thing that happened. Offset is its position in the log: 0, 1, 2, …
type Event struct {
	Offset int64  `json:"offset"`
	Type   string `json:"type"` // tool.completed, tool.failed or tool.cached
	Tool   string `json:"tool"`
}

// Log is an append-only file with one JSON event per line.
type Log struct {
	mu   sync.Mutex
	f    *os.File
	next int64
}

// Open continues the log at path, or starts one. A last line cut short by a crash is dropped.
// (The Go track's 08-durable-log builds a log that also detects damaged records.)
func Open(path string) (*Log, error) {
	f, err := os.OpenFile(path, os.O_CREATE|os.O_RDWR, 0o600)
	if err != nil {
		return nil, err
	}
	l := &Log{f: f}
	var size int64
	r := bufio.NewReader(f)
	for {
		line, err := r.ReadBytes('\n')
		if errors.Is(err, io.EOF) {
			break
		}
		if err != nil {
			return nil, errors.Join(err, f.Close())
		}
		size += int64(len(line))
		l.next++
	}
	if err := f.Truncate(size); err != nil {
		return nil, errors.Join(err, f.Close())
	}
	if _, err := f.Seek(size, io.SeekStart); err != nil {
		return nil, errors.Join(err, f.Close())
	}
	return l, nil
}

// Append gives the event the next offset and writes it to disk before returning.
func (l *Log) Append(kind, tool string) (int64, error) {
	l.mu.Lock()
	defer l.mu.Unlock()
	b, err := json.Marshal(Event{Offset: l.next, Type: kind, Tool: tool})
	if err != nil {
		return 0, err
	}
	if _, err := l.f.Write(append(b, '\n')); err != nil {
		return 0, err
	}
	if err := l.f.Sync(); err != nil {
		return 0, err
	}
	l.next++
	return l.next - 1, nil
}

// ReadFrom returns up to max events, starting at offset. None means the reader has caught up.
func (l *Log) ReadFrom(offset int64, max int) ([]Event, error) {
	f, err := os.Open(l.f.Name())
	if err != nil {
		return nil, err
	}
	defer f.Close()
	l.mu.Lock()
	end := l.next // a line being written right now is not ours to read yet
	l.mu.Unlock()
	var out []Event
	d := json.NewDecoder(f)
	for i := int64(0); i < end && len(out) < max; i++ {
		var e Event
		if err := d.Decode(&e); err != nil {
			return nil, fmt.Errorf("events: offset %d: %w", i, err)
		}
		if e.Offset >= offset {
			out = append(out, e)
		}
	}
	return out, nil
}

// Close closes the file.
func (l *Log) Close() error { return l.f.Close() }
