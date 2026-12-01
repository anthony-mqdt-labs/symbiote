package queue

import (
	"bufio"
	"encoding/binary"
	"encoding/json"
	"errors"
	"fmt"
	"hash/crc32"
	"io"
	"os"
)

// Record layout: 4-byte big-endian body length, 4-byte CRC-32 (IEEE) of the body, JSON body.
const recHeader = 8

// ErrCorrupt means a bad record sits before the end of the log: not a crash mid-append,
// but damage. Replaying past it would silently drop or invent jobs.
var ErrCorrupt = errors.New("joblog: corrupt record before end of log")

// JobLog is an append-only, write-ahead log of accepted jobs.
type JobLog struct {
	f *os.File
}

// OpenLog opens (or creates) the log at path, replays it, and drops a torn tail so the
// next append starts on a record boundary.
func OpenLog(path string) (*JobLog, []Job, error) {
	f, err := os.OpenFile(path, os.O_RDWR|os.O_CREATE, 0o600)
	if err != nil {
		return nil, nil, err
	}
	jobs, good, err := Replay(f)
	if err == nil {
		err = f.Truncate(good)
	}
	if err == nil {
		_, err = f.Seek(good, io.SeekStart)
	}
	if err != nil {
		f.Close()
		return nil, nil, err
	}
	return &JobLog{f: f}, jobs, nil
}

func encodeRecord(j Job) ([]byte, error) {
	body, err := json.Marshal(j)
	if err != nil {
		return nil, err
	}
	rec := make([]byte, recHeader+len(body))
	binary.BigEndian.PutUint32(rec[0:4], uint32(len(body)))
	binary.BigEndian.PutUint32(rec[4:8], crc32.ChecksumIEEE(body))
	copy(rec[recHeader:], body)
	return rec, nil
}

// Append writes j as one record and fsyncs before returning: only then may the caller
// acknowledge the job to its producer.
func (l *JobLog) Append(j Job) error {
	rec, err := encodeRecord(j)
	if err != nil {
		return err
	}
	if _, err := l.f.Write(rec); err != nil {
		return err
	}
	return l.f.Sync()
}

// Close closes the underlying file.
func (l *JobLog) Close() error { return l.f.Close() }

// Replay decodes records from r and returns the jobs plus the offset just past the last
// good record. A torn final record (short header, short body, or bad checksum with nothing
// after it) is what a crash mid-append leaves: it is dropped, not an error. A bad record
// with more data after it, or a length over MaxJobBytes, is ErrCorrupt.
func Replay(r io.Reader) ([]Job, int64, error) {
	br := bufio.NewReader(r)
	var jobs []Job
	var good int64
	hdr := make([]byte, recHeader)
	for {
		if _, err := io.ReadFull(br, hdr); errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
			return jobs, good, nil // clean end, or torn header
		} else if err != nil {
			return jobs, good, err
		}
		n := binary.BigEndian.Uint32(hdr[0:4])
		if n > MaxJobBytes {
			return jobs, good, fmt.Errorf("%w: offset %d: length %d over MaxJobBytes", ErrCorrupt, good, n)
		}
		body := make([]byte, n)
		if _, err := io.ReadFull(br, body); errors.Is(err, io.EOF) || errors.Is(err, io.ErrUnexpectedEOF) {
			return jobs, good, nil // torn body
		} else if err != nil {
			return jobs, good, err
		}
		var j Job
		if crc32.ChecksumIEEE(body) != binary.BigEndian.Uint32(hdr[4:8]) || json.Unmarshal(body, &j) != nil {
			if _, err := br.Peek(1); errors.Is(err, io.EOF) {
				return jobs, good, nil // torn last record
			}
			return jobs, good, fmt.Errorf("%w: offset %d: bad checksum", ErrCorrupt, good)
		}
		jobs = append(jobs, j)
		good += int64(recHeader) + int64(n)
	}
}
