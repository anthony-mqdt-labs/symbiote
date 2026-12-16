package tool

import "testing"

func TestStatsRecord(t *testing.T) {
	var s Stats
	s.Record("search", false)
	s.Record("fetch", true)
	s.Record("fetch", true)
	if s.Total != 3 {
		t.Fatalf("Total = %d after 3 calls, want 3 (did Record change a copy?)", s.Total)
	}
	if s.Failed["fetch"] != 2 {
		t.Fatalf("Failed[fetch] = %d, want 2", s.Failed["fetch"])
	}
	if n, found := s.Failed["search"]; found {
		t.Fatalf("Failed has an entry for search (%d), which never failed", n)
	}
}
