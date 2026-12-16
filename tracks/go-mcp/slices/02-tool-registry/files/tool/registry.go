package tool

import (
	"context"
	"encoding/json"
	"errors"
)

var (
	ErrDuplicate = errors.New("tool: name already registered")
	ErrUnknown   = errors.New("tool: unknown tool")
)

// Spec is what a client sees in tools/list.
type Spec struct {
	Name        string
	Version     string
	Description string
	InputSchema json.RawMessage // JSON Schema of the arguments, an object
	ReadOnly    bool            // calling it changes nothing, so its result may be cached
}

// Tool is anything with these two methods. A type never says that it implements Tool.
type Tool interface {
	Spec() Spec
	Call(ctx context.Context, args json.RawMessage) (string, error)
}

// Registry holds the tools the server offers. Add every tool before serving.
type Registry struct {
	tools map[string]Tool
}

// Add rejects a bad name (ErrBadName) and a name that is taken (ErrDuplicate).
func (r *Registry) Add(t Tool) error {
	// TODO
	return nil
}

// Get returns ErrUnknown for a name nobody added.
func (r *Registry) Get(name string) (Tool, error) {
	// TODO
	return nil, nil
}

// List returns every Spec, sorted by name.
func (r *Registry) List() []Spec {
	// TODO
	return nil
}
