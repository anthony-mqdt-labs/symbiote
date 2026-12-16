package tool

// Stats counts tool calls. The zero value is ready to use: `var s Stats`.
type Stats struct {
	Total  int
	Failed map[string]int // failures per tool name
}

// Record counts one call, and one failure for the tool when failed is true.
//
// TODO: this runs, but the caller's Stats never changes. Find out why, then count failures too.
func (s Stats) Record(name string, failed bool) {
	s.Total++
}
