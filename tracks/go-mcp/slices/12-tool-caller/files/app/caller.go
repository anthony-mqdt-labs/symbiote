// Package app is one tool call from start to finish.
package app

import (
	"context"
	"encoding/json"

	"example.com/toolserver/cache"
	"example.com/toolserver/events"
	"example.com/toolserver/run"
	"example.com/toolserver/tool"
)

// Caller joins the parts you built. All fields are required.
type Caller struct {
	Tools  *tool.Registry
	Runner *run.Runner
	Cache  *cache.Cache
	Events *events.Log
}

// Call runs the named tool for user.
//
//   - A read-only tool's result comes from the cache when it is there, without using a slot.
//   - Only a read-only tool's success is cached.
//   - Every call to a known tool appends one event: tool.cached, tool.completed or tool.failed.
//   - If that append fails, log it (slog) and still return the result.
func (c *Caller) Call(ctx context.Context, user, name string, args json.RawMessage) (string, error) {
	// TODO: this runs the tool and nothing else.
	t, err := c.Tools.Get(name)
	if err != nil {
		return "", err
	}
	return c.Runner.Do(ctx, func(ctx context.Context) (string, error) { return t.Call(ctx, args) })
}
