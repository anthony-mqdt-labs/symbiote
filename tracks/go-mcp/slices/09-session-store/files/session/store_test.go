package session

import (
	"errors"
	"path/filepath"
	"slices"
	"testing"
)

func open(t *testing.T, path string) *Store {
	t.Helper()
	s, err := Open(path)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

func TestSessionSurvivesRestart(t *testing.T) {
	path := filepath.Join(t.TempDir(), "sessions.json")
	s := open(t, path)
	id, err := s.Create("ana")
	if err != nil || len(id) < 26 {
		t.Fatalf("Create = %q, %v, want an id of 26 or more random characters", id, err)
	}
	for _, m := range []string{"hello", "and again"} {
		if err := s.Append("ana", id, m); err != nil {
			t.Fatalf("Append(%q) = %v", m, err)
		}
	}

	s = open(t, path) // the process restarted
	got, err := s.History("ana", id)
	if err != nil || !slices.Equal(got, []string{"hello", "and again"}) {
		t.Fatalf("History after a restart = %q, %v, want both messages", got, err)
	}
	got[0] = "changed by the caller"
	if again, _ := s.History("ana", id); again[0] != "hello" {
		t.Fatal("History handed out the store's own slice: a caller just rewrote the past")
	}
}

func TestSessionBelongsToItsUser(t *testing.T) {
	s := open(t, filepath.Join(t.TempDir(), "sessions.json"))
	id, _ := s.Create("ana")
	if other, _ := s.Create("ana"); other == id {
		t.Fatal("two conversations got the same id")
	}
	for name, c := range map[string][2]string{"ben with ana's id": {"ben", id}, "an id that never existed": {"ana", "nope"}} {
		if err := s.Append(c[0], c[1], "hi"); !errors.Is(err, ErrNotFound) {
			t.Errorf("Append by %s = %v, want ErrNotFound", name, err)
		}
		if h, err := s.History(c[0], c[1]); !errors.Is(err, ErrNotFound) {
			t.Errorf("History by %s = %q, %v, want ErrNotFound", name, h, err)
		}
	}
	if h, _ := s.History("ana", id); len(h) != 0 {
		t.Fatalf("ana's conversation has %q in it, want nothing", h)
	}
}
