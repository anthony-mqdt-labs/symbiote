package mcpsrv

import (
	"net/http"

	"github.com/modelcontextprotocol/go-sdk/mcp"
)

// MaxBody is the largest request the server reads.
const MaxBody = 1 << 20

// Handler serves s at /mcp, and a health check at /healthz.
//
// /mcp is stateless: no request depends on an earlier one, so any copy of the server can answer
// any request. Requests that a browser sends from another site are refused.
func Handler(s *mcp.Server) http.Handler {
	mux := http.NewServeMux()
	// TODO: GET /healthz answers 200.
	// TODO: /mcp is mcp.NewStreamableHTTPHandler with Stateless and MaxRequestBodyBytes set,
	// wrapped in http.NewCrossOriginProtection().
	return mux
}
