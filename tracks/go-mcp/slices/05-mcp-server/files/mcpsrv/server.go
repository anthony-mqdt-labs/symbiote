// Package mcpsrv offers the registered tools over the Model Context Protocol.
package mcpsrv

import (
	"context"
	"encoding/json"

	"example.com/toolserver/tool"
	"github.com/modelcontextprotocol/go-sdk/mcp"
)

// Call runs one tool. The server does not care how: directly, cached, or on another machine.
type Call func(ctx context.Context, name string, args json.RawMessage) (string, error)

// New returns an MCP server offering every tool in reg. Each tools/call goes through call.
func New(reg *tool.Registry, call Call) *mcp.Server {
	s := mcp.NewServer(&mcp.Implementation{Name: "toolserver", Version: "0.1.0"}, nil)
	// TODO: for each spec in reg.List(), s.AddTool(&mcp.Tool{...}, handler).
	// A tool that fails is a result with IsError set, not a Go error from the handler.
	return s
}
