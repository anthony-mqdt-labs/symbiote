// Package session keeps conversations. MCP has no sessions of its own since 2026-07-28: the
// server hands out an id, and the client passes it back as an ordinary tool argument.
package session

import (
	"crypto/rand"
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"slices"
	"sync"
)

// ErrNotFound is the answer for an id that does not exist and for one that is someone else's.
var ErrNotFound = errors.New("session: not found")

type conversation struct {
	User     string
	Messages []string
}

// Store keeps every conversation in one file. This is not the cache: nothing here is evicted.
type Store struct {
	path string
	mu   sync.Mutex
	all  map[string]conversation
}

// Open reads the file at path, or starts empty if there is none.
func Open(path string) (*Store, error) {
	s := &Store{path: path, all: make(map[string]conversation)}
	b, err := os.ReadFile(path)
	if errors.Is(err, fs.ErrNotExist) {
		return s, nil
	}
	if err != nil {
		return nil, err
	}
	return s, json.Unmarshal(b, &s.all)
}

// Create starts a conversation for user and returns its id, which nobody can guess.
func (s *Store) Create(user string) (string, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	id := rand.Text()
	s.all[id] = conversation{User: user}
	if err := s.save(); err != nil {
		delete(s.all, id)
		return "", err
	}
	return id, nil
}

// Append adds a message to user's conversation id, and saves it before returning.
func (s *Store) Append(user, id, message string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	old, ok := s.all[id]
	if !ok || old.User != user {
		return ErrNotFound
	}
	s.all[id] = conversation{User: user, Messages: append(slices.Clone(old.Messages), message)}
	if err := s.save(); err != nil {
		s.all[id] = old // not saved, so it did not happen
		return err
	}
	return nil
}

// History returns a copy of the messages in user's conversation id, oldest first.
func (s *Store) History(user, id string) ([]string, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	c, ok := s.all[id]
	if !ok || c.User != user {
		return nil, ErrNotFound
	}
	return slices.Clone(c.Messages), nil
}

// save writes a new file and renames it over the old one, so a crash leaves one or the other,
// never half of each. It needs s.mu held.
func (s *Store) save() error {
	b, err := json.Marshal(s.all)
	if err != nil {
		return err
	}
	tmp := s.path + ".tmp"
	if err := os.WriteFile(tmp, b, 0o600); err != nil {
		return err
	}
	return os.Rename(tmp, s.path)
}
