package queue

import (
	"bytes"
	"encoding/binary"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"testing"
)

func jobIDs(jobs []Job) []string {
	ids := []string{}
	for _, j := range jobs {
		ids = append(ids, j.ID)
	}
	return ids
}

func TestJobLogReplay(t *testing.T) {
	var log []byte
	var ends []int // ends[i] = offset just past record i
	for _, id := range []string{"a", "b", "c"} {
		rec, err := encodeRecord(Job{ID: id})
		if err != nil {
			t.Fatal(err)
		}
		log = append(log, rec...)
		ends = append(ends, len(log))
	}
	edit := func(f func(b []byte)) []byte {
		b := append([]byte(nil), log...)
		f(b)
		return b
	}
	// Change "b" to "c" inside record 1: still valid JSON, so only the checksum can catch it.
	bAt := ends[0] + bytes.Index(log[ends[0]:], []byte(`"b"`)) + 1

	tests := []struct {
		name     string
		data     []byte
		wantIDs  []string
		wantGood int
		wantErr  error
	}{
		{"clean log", log, []string{"a", "b", "c"}, ends[2], nil},
		{"empty log", nil, []string{}, 0, nil},
		{"torn header", log[:ends[1]+3], []string{"a", "b"}, ends[1], nil},
		{"torn body", log[:len(log)-2], []string{"a", "b"}, ends[1], nil},
		{"bad checksum on last record", edit(func(b []byte) { b[len(b)-1] ^= 0xff }), []string{"a", "b"}, ends[1], nil},
		{"bad checksum mid-log", edit(func(b []byte) { b[bAt] ^= 1 }), []string{"a"}, ends[0], ErrCorrupt},
		{"absurd length mid-log", edit(func(b []byte) { binary.BigEndian.PutUint32(b[ends[0]:], MaxJobBytes+1) }), []string{"a"}, ends[0], ErrCorrupt},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			jobs, good, err := Replay(bytes.NewReader(tc.data))
			if tc.wantErr == nil && err != nil {
				t.Fatalf("err = %v, want nil: a torn tail is a crash mid-append, not an error", err)
			}
			if tc.wantErr != nil && !errors.Is(err, tc.wantErr) {
				t.Fatalf("err = %v, want %v", err, tc.wantErr)
			}
			if got := jobIDs(jobs); !reflect.DeepEqual(got, tc.wantIDs) {
				t.Errorf("jobs = %v, want %v", got, tc.wantIDs)
			}
			if good != int64(tc.wantGood) {
				t.Errorf("good offset = %d, want %d", good, tc.wantGood)
			}
		})
	}
}

func TestJobLogAppendAfterTornTail(t *testing.T) {
	path := filepath.Join(t.TempDir(), "jobs.log")
	l, jobs, err := OpenLog(path)
	if err != nil || len(jobs) != 0 {
		t.Fatalf("OpenLog(new) = %v, %v; want empty, nil", jobs, err)
	}
	for _, id := range []string{"a", "b"} {
		if err := l.Append(Job{ID: id}); err != nil {
			t.Fatal(err)
		}
	}
	l.Close()

	// Simulate a crash mid-append: the last record lost its final 3 bytes.
	fi, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Truncate(path, fi.Size()-3); err != nil {
		t.Fatal(err)
	}

	l, jobs, err = OpenLog(path)
	if err != nil {
		t.Fatalf("OpenLog after a torn append: %v (a crash must not make the log unopenable)", err)
	}
	if got := jobIDs(jobs); !reflect.DeepEqual(got, []string{"a"}) {
		t.Fatalf("replayed %v, want [a]", got)
	}
	if err := l.Append(Job{ID: "c"}); err != nil {
		t.Fatal(err)
	}
	l.Close()

	l, jobs, err = OpenLog(path)
	if err != nil {
		t.Fatalf("reopen after append: %v", err)
	}
	defer l.Close()
	if got := jobIDs(jobs); !reflect.DeepEqual(got, []string{"a", "c"}) {
		t.Fatalf("replayed %v, want [a c]: the append after recovery must be readable", got)
	}
}
