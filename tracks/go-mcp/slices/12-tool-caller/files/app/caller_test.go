package app

import (
	"context"
	"encoding/json"
	"errors"
	"path/filepath"
	"testing"
	"time"

	"example.com/toolserver/cache"
	"example.com/toolserver/events"
	"example.com/toolserver/run"
	"example.com/toolserver/tool"
)

type counter struct {
	spec  tool.Spec
	err   error
	calls int
}

func (c *counter) Spec() tool.Spec { return c.spec }
func (c *counter) Call(context.Context, json.RawMessage) (string, error) {
	c.calls++
	return "result", c.err
}

func newCaller(t *testing.T, tools ...*counter) *Caller {
	t.Helper()
	log, err := events.Open(filepath.Join(t.TempDir(), "events.jsonl"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = log.Close() })
	reg := &tool.Registry{}
	for _, tl := range tools {
		if err := reg.Add(tl); err != nil {
			t.Fatal(err)
		}
	}
	return &Caller{Tools: reg, Runner: run.New(1), Cache: cache.New(10, time.Minute), Events: log}
}

func call(t *testing.T, c *Caller, user, name string) error {
	t.Helper()
	ctx, cancel := context.WithTimeout(t.Context(), time.Second)
	defer cancel()
	out, err := c.Call(ctx, user, name, json.RawMessage(`{"q":1}`))
	if err == nil && out != "result" {
		t.Fatalf("%s for %s = %q, want result", name, user, out)
	}
	return err
}

func TestCallerCachesReadOnlySuccess(t *testing.T) {
	read := &counter{spec: tool.Spec{Name: "lookup", ReadOnly: true}}
	write := &counter{spec: tool.Spec{Name: "send_mail"}}
	broken := &counter{spec: tool.Spec{Name: "flaky", ReadOnly: true}, err: errors.New("503")}
	c := newCaller(t, read, write, broken)
	for range 2 {
		if err := errors.Join(call(t, c, "ana", "lookup"), call(t, c, "ana", "send_mail")); err != nil {
			t.Fatal(err)
		}
		if err := call(t, c, "ana", "flaky"); err == nil {
			t.Fatal("flaky succeeded: its error was lost")
		}
	}
	if read.calls != 1 {
		t.Errorf("lookup ran %d times for the same call, want 1 and a cache hit", read.calls)
	}
	if write.calls != 2 {
		t.Errorf("send_mail ran %d times for 2 calls: a tool that changes things must always run", write.calls)
	}
	if broken.calls != 2 {
		t.Errorf("flaky ran %d times for 2 calls: a failure must not be cached", broken.calls)
	}
	if _ = call(t, c, "ben", "lookup"); read.calls != 2 {
		t.Errorf("ben's lookup was answered from ana's cache")
	}
}

func TestCallerRecordsEveryCall(t *testing.T) {
	read := &counter{spec: tool.Spec{Name: "lookup", ReadOnly: true}}
	broken := &counter{spec: tool.Spec{Name: "flaky"}, err: errors.New("503")}
	c := newCaller(t, read, broken)
	_ = call(t, c, "ana", "lookup")
	_ = call(t, c, "ana", "lookup")
	_ = call(t, c, "ana", "flaky")
	if err := call(t, c, "ana", "nope"); !errors.Is(err, tool.ErrUnknown) {
		t.Fatalf("unknown tool = %v, want ErrUnknown", err)
	}
	evs, err := c.Events.ReadFrom(0, 10)
	if err != nil {
		t.Fatal(err)
	}
	got := ""
	for _, e := range evs {
		got += e.Type + "(" + e.Tool + ") "
	}
	if want := "tool.completed(lookup) tool.cached(lookup) tool.failed(flaky) "; got != want {
		t.Fatalf("events = %s\nwant     %s", got, want)
	}
}

func TestCallerWorksWithoutTheEventLog(t *testing.T) {
	read := &counter{spec: tool.Spec{Name: "lookup", ReadOnly: true}}
	c := newCaller(t, read)
	_ = c.Events.Close() // a full disk looks the same from here
	if err := call(t, c, "ana", "lookup"); err != nil {
		t.Fatalf("the tool worked but the call failed: %v", err)
	}
}
