package tool

import (
	"context"
	"encoding/json"
	"errors"
	"testing"
)

// fake has Spec and Call, so it is a Tool. Nothing declares it.
type fake string

func (f fake) Spec() Spec { return Spec{Name: string(f)} }
func (f fake) Call(context.Context, json.RawMessage) (string, error) {
	return "from " + string(f), nil
}

func TestRegistry(t *testing.T) {
	var r Registry
	for _, name := range []string{"search", "fetch", "lookup"} {
		if err := r.Add(fake(name)); err != nil {
			t.Fatalf("Add(%s) = %v, want nil", name, err)
		}
	}
	if err := r.Add(fake("fetch")); !errors.Is(err, ErrDuplicate) {
		t.Fatalf("Add(fetch) twice = %v, want ErrDuplicate", err)
	}
	if err := r.Add(fake("not ok")); !errors.Is(err, ErrBadName) {
		t.Fatalf("Add(%q) = %v, want ErrBadName", "not ok", err)
	}

	got, err := r.Get("lookup")
	if err != nil || got == nil {
		t.Fatalf("Get(lookup) = %v, %v, want the tool", got, err)
	}
	if out, _ := got.Call(context.Background(), nil); out != "from lookup" {
		t.Fatalf("Get(lookup) returned the wrong tool: %q", out)
	}
	if _, err := r.Get("nope"); !errors.Is(err, ErrUnknown) {
		t.Fatalf("Get(nope) error = %v, want ErrUnknown", err)
	}
}

func TestRegistryListIsSorted(t *testing.T) {
	var r Registry
	for _, name := range []string{"e", "b", "d", "a", "c"} {
		_ = r.Add(fake(name))
	}
	for range 20 { // map order changes from run to run: one lucky pass proves nothing
		names := ""
		for _, s := range r.List() {
			names += s.Name
		}
		if names != "abcde" {
			t.Fatalf("List order = %q, want %q", names, "abcde")
		}
	}
}
