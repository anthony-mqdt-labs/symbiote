package tool

// Stats counts tool calls. The zero value is ready to use: `var s Stats`.
type Stats struct {
	Total  int
	Failed map[string]int // failures per tool name
}

// Record counts one call, and one failure for the tool when failed is true.
func (s *Stats) Record(name string, failed bool) {
	s.Total++
	if !failed {
		return
	}
	if s.Failed == nil {
		s.Failed = make(map[string]int)
	}
	s.Failed[name]++
}
