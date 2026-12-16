// Package fetch makes HTTP requests to URLs that a model, or a web page it read, came up with.
package fetch

import (
	"errors"
	"fmt"
	"net"
	"net/http"
	"net/netip"
	"syscall"
	"time"
)

// ErrBlocked reports an address that is not on the public internet.
var ErrBlocked = errors.New("fetch: address not allowed")

// global6 is the only part of IPv6 in use on the public internet.
var global6 = netip.MustParsePrefix("2000::/3")

// reserved are ranges that netip's own methods do not cover.
var reserved = []netip.Prefix{
	netip.MustParsePrefix("0.0.0.0/8"),
	netip.MustParsePrefix("100.64.0.0/10"), // inside carriers and some clouds
	netip.MustParsePrefix("192.0.0.0/24"),
	netip.MustParsePrefix("198.18.0.0/15"),
	netip.MustParsePrefix("240.0.0.0/4"),
	netip.MustParsePrefix("2001::/23"),
	netip.MustParsePrefix("2001:db8::/32"),
	netip.MustParsePrefix("2002::/16"), // IPv4 addresses in IPv6 clothes
	netip.MustParsePrefix("3fff::/20"),
}

// Public reports whether addr is on the public internet, so a tool may connect to it.
func Public(addr netip.Addr) bool {
	addr = addr.Unmap()
	if !addr.IsGlobalUnicast() || addr.IsPrivate() {
		return false
	}
	if addr.Is6() && !global6.Contains(addr) {
		return false
	}
	for _, p := range reserved {
		if p.Contains(addr) {
			return false
		}
	}
	return true
}

// Client returns an HTTP client that connects only to public addresses.
//
// The check runs on the address being dialled, after DNS and again on every redirect. Checking
// the URL's host name first would leave time for its DNS answer to change.
func Client() *http.Client {
	d := &net.Dialer{Timeout: 5 * time.Second, Control: func(_, address string, _ syscall.RawConn) error {
		ap, err := netip.ParseAddrPort(address)
		if err != nil || !Public(ap.Addr()) {
			return fmt.Errorf("%w: %s", ErrBlocked, address)
		}
		return nil
	}}
	// No Proxy: a proxy would do the dialling, and this check would see only the proxy.
	return &http.Client{Timeout: 15 * time.Second, Transport: &http.Transport{DialContext: d.DialContext}}
}
