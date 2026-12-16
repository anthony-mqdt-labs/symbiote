package fetch

import (
	"errors"
	"net/http"
	"net/http/httptest"
	"net/netip"
	"testing"
)

func TestPublic(t *testing.T) {
	tests := []struct {
		addr string
		want bool
		why  string
	}{
		{"93.184.215.14", true, "an ordinary website"},
		{"2606:4700:4700::1111", true, "an ordinary IPv6 host"},
		{"127.0.0.1", false, "this machine"},
		{"::1", false, "this machine, IPv6"},
		{"10.1.2.3", false, "private network"},
		{"192.168.1.1", false, "your router"},
		{"fd00::1", false, "private IPv6 network"},
		{"169.254.169.254", false, "cloud metadata: it hands out credentials"},
		{"fe80::1", false, "link-local IPv6"},
		{"224.0.0.1", false, "multicast"},
		{"0.0.0.0", false, "unspecified: many systems connect it to this machine"},
		{"100.100.100.200", false, "reserved, and metadata on one cloud"},
		{"::ffff:127.0.0.1", false, "this machine, IPv4 written as IPv6"},
		{"::ffff:169.254.169.254", false, "metadata, IPv4 written as IPv6"},
		{"::ffff:100.100.100.200", false, "reserved, IPv4 written as IPv6"},
		{"64:ff9b::a9fe:a9fe", false, "metadata, through NAT64"},
		{"64:ff9b:1::a9fe:a9fe", false, "metadata, through a local NAT64"},
		{"2002:a9fe:a9fe::1", false, "metadata, through 6to4"},
		{"::7f00:1", false, "this machine, in an old IPv4 form"},
		{"fec0::1", false, "private IPv6 network, old form"},
	}
	for _, tt := range tests {
		if got := Public(netip.MustParseAddr(tt.addr)); got != tt.want {
			t.Errorf("Public(%s) = %v, want %v: %s", tt.addr, got, tt.want, tt.why)
		}
	}
}

func TestPublicGuardsTheClient(t *testing.T) {
	reached := false
	srv := httptest.NewServer(http.HandlerFunc(func(http.ResponseWriter, *http.Request) { reached = true }))
	defer srv.Close()
	res, err := Client().Get(srv.URL)
	if err == nil {
		res.Body.Close()
	}
	if reached || !errors.Is(err, ErrBlocked) {
		t.Fatalf("GET %s: reached=%v err=%v, want ErrBlocked before any request", srv.URL, reached, err)
	}
}
