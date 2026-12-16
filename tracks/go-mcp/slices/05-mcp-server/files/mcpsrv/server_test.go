package mcpsrv

import (
	"context"
	"encoding/json"
	"errors"
	"testing"

	"example.com/toolserver/tool"
	"github.com/modelcontextprotocol/go-sdk/mcp"
)

type fake struct {
	name string
	err  error
}

func (f fake) Spec() tool.Spec {
	return tool.Spec{Name: f.name, Description: "about " + f.name, InputSchema: json.RawMessage(`{"type":"object"}`), ReadOnly: true}
}

func (f fake) Call(_ context.Context, args json.RawMessage) (string, error) {
	return f.name + " got " + string(args), f.err
}

func newServer(t *testing.T) *mcp.Server {
	t.Helper()
	var reg tool.Registry
	for _, f := range []fake{{name: "lookup"}, {name: "broken", err: errors.New("upstream said 503")}} {
		if err := reg.Add(f); err != nil {
			t.Fatal(err)
		}
	}
	return New(&reg, func(ctx context.Context, name string, args json.RawMessage) (string, error) {
		tl, err := reg.Get(name)
		if err != nil {
			return "", err
		}
		return tl.Call(ctx, args)
	})
}

func text(res *mcp.CallToolResult) string {
	if len(res.Content) == 0 {
		return ""
	}
	tc, _ := res.Content[0].(*mcp.TextContent)
	if tc == nil {
		return ""
	}
	return tc.Text
}

func TestMCPServer(t *testing.T) {
	ctx := t.Context()
	st, ct := mcp.NewInMemoryTransports()
	if _, err := newServer(t).Connect(ctx, st, nil); err != nil {
		t.Fatal(err)
	}
	cs, err := mcp.NewClient(&mcp.Implementation{Name: "test"}, nil).Connect(ctx, ct, nil)
	if err != nil {
		t.Fatal(err)
	}
	defer cs.Close()

	list, err := cs.ListTools(ctx, nil)
	if err != nil {
		t.Fatalf("tools/list failed: %v (no tools registered yet?)", err)
	}
	if len(list.Tools) != 2 {
		t.Fatalf("tools/list returned %d tools, want 2", len(list.Tools))
	}
	for _, tl := range list.Tools {
		if tl.Description != "about "+tl.Name || tl.Annotations == nil || !tl.Annotations.ReadOnlyHint {
			t.Fatalf("tool %s: description %q, annotations %+v, want both from its Spec", tl.Name, tl.Description, tl.Annotations)
		}
	}

	res, err := cs.CallTool(ctx, &mcp.CallToolParams{Name: "lookup", Arguments: map[string]any{"q": "go"}})
	if err != nil {
		t.Fatalf("tools/call lookup: %v", err)
	}
	if got := text(res); res.IsError || got != `lookup got {"q":"go"}` {
		t.Fatalf("lookup = %q (IsError %v)", got, res.IsError)
	}

	res, err = cs.CallTool(ctx, &mcp.CallToolParams{Name: "broken"})
	if err != nil {
		t.Fatalf("a failing tool became a protocol error: %v (the model never sees those)", err)
	}
	if !res.IsError || text(res) != "upstream said 503" {
		t.Fatalf("broken = %q (IsError %v), want the error text with IsError set", text(res), res.IsError)
	}
}
