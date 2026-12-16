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
	for _, spec := range reg.List() {
		s.AddTool(&mcp.Tool{
			Name:        spec.Name,
			Description: spec.Description,
			InputSchema: spec.InputSchema,
			Annotations: &mcp.ToolAnnotations{ReadOnlyHint: spec.ReadOnly},
		}, func(ctx context.Context, req *mcp.CallToolRequest) (*mcp.CallToolResult, error) {
			out, err := call(ctx, spec.Name, req.Params.Arguments)
			if err != nil {
				return result(err.Error(), true), nil
			}
			return result(out, false), nil
		})
	}
	return s
}

func result(text string, failed bool) *mcp.CallToolResult {
	return &mcp.CallToolResult{Content: []mcp.Content{&mcp.TextContent{Text: text}}, IsError: failed}
}
