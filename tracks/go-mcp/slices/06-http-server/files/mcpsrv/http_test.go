package mcpsrv

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"sync/atomic"
	"testing"

	"github.com/modelcontextprotocol/go-sdk/mcp"
)

func TestHTTPHealth(t *testing.T) {
	rec := httptest.NewRecorder()
	Handler(newServer(t)).ServeHTTP(rec, httptest.NewRequest("GET", "/healthz", nil))
	if rec.Code != http.StatusOK {
		t.Fatalf("GET /healthz = %d, want 200", rec.Code)
	}
}

// Two separate servers take turns, as they would behind a load balancer.
func TestHTTPAnyCopyAnswers(t *testing.T) {
	copies := []http.Handler{Handler(newServer(t)), Handler(newServer(t))}
	var n atomic.Int64
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		copies[n.Add(1)%2].ServeHTTP(w, r)
	}))
	defer srv.Close()

	ctx := t.Context()
	tr := &mcp.StreamableClientTransport{Endpoint: srv.URL + "/mcp", DisableStandaloneSSE: true, MaxRetries: -1}
	cs, err := mcp.NewClient(&mcp.Implementation{Name: "test"}, nil).Connect(ctx, tr, nil)
	if err != nil {
		t.Fatalf("connect: %v", err)
	}
	defer cs.Close()
	for i := range 4 {
		res, err := cs.CallTool(ctx, &mcp.CallToolParams{Name: "lookup"})
		if err != nil {
			t.Fatalf("call %d: %v (does the server remember a session the other copy has not seen?)", i, err)
		}
		if !strings.HasPrefix(text(res), "lookup got") {
			t.Fatalf("call %d = %q", i, text(res))
		}
	}
}

func TestHTTPRefuses(t *testing.T) {
	h := Handler(newServer(t))
	post := func(body string, header ...string) int {
		req := httptest.NewRequest("POST", "http://localhost/mcp", strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
		req.Header.Set("Accept", "application/json, text/event-stream")
		for i := 0; i+1 < len(header); i += 2 {
			req.Header.Set(header[i], header[i+1])
		}
		rec := httptest.NewRecorder()
		h.ServeHTTP(rec, req)
		return rec.Code
	}
	if code := post("{}", "Sec-Fetch-Site", "cross-site", "Origin", "https://evil.example"); code != http.StatusForbidden {
		t.Fatalf("request from another website = %d, want 403", code)
	}
	if code := post(strings.Repeat(" ", MaxBody+1)); code != http.StatusRequestEntityTooLarge {
		t.Fatalf("request over MaxBody = %d, want 413", code)
	}
}
