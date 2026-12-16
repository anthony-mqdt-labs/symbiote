package tool

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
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
	name := t.Spec().Name
	if err := ValidateName(name); err != nil {
		return fmt.Errorf("%w: %q", err, name)
	}
	if _, taken := r.tools[name]; taken {
		return fmt.Errorf("%w: %q", ErrDuplicate, name)
	}
	if r.tools == nil {
		r.tools = make(map[string]Tool)
	}
	r.tools[name] = t
	return nil
}

// Get returns ErrUnknown for a name nobody added.
func (r *Registry) Get(name string) (Tool, error) {
	t, ok := r.tools[name]
	if !ok {
		return nil, fmt.Errorf("%w: %q", ErrUnknown, name)
	}
	return t, nil
}

// List returns every Spec, sorted by name.
func (r *Registry) List() []Spec {
	specs := make([]Spec, 0, len(r.tools))
	for _, t := range r.tools {
		specs = append(specs, t.Spec())
	}
	slices.SortFunc(specs, func(a, b Spec) int { return strings.Compare(a.Name, b.Name) })
	return specs
}
