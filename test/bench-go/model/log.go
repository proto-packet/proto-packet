package model

import "fmt"

// LogEntry is an entry of an HTTP log.
type LogEntry struct {
	Timestamp int64
	Address   string
	Method    string
	Path      string
	Status    uint16
	Size      uint32
	UserAgent string
}

// Log is an HTTP log, which is a list of records with short strings.
type Log struct {
	Entries []LogEntry
}

// The values that the entries of a log pick from.
var (
	logMethods  = []string{"GET", "GET", "GET", "POST", "DELETE"}
	logAreas    = []string{"users", "orders", "items", "sessions", "search", "reports"}
	logStatuses = []uint16{200, 200, 200, 200, 201, 304, 404, 500}
	logAgents   = []string{
		"Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15",
		"Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
		"Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0",
		"curl/8.7.1",
		"okhttp/4.12.0",
	}
)

// NewLog creates the dataset with the count of entries.
func NewLog(count int) Log {
	r := &rng{state: 0x9E37_79B9_7F4A_7C15}
	timestamp := int64(1_763_424_000_000)
	entries := make([]LogEntry, count)
	for i := range entries {
		// the order of the calls is the order of the numbers, so each is a statement of its own
		timestamp += int64(r.below(250))
		a, b, c, d := 10+r.below(200), r.below(256), r.below(256), 1+r.below(254)
		method := pick(r, logMethods)
		version, area, id := 1+r.below(3), pick(r, logAreas), r.below(1_000_000)
		status := pick(r, logStatuses)
		size := uint32(r.below(250_000))
		entries[i] = LogEntry{
			Timestamp: timestamp,
			Address:   fmt.Sprintf("%d.%d.%d.%d", a, b, c, d),
			Method:    method,
			Path:      fmt.Sprintf("/api/v%d/%s/%d", version, area, id),
			Status:    status,
			Size:      size,
			UserAgent: pick(r, logAgents),
		}
	}
	return Log{Entries: entries}
}

// Title gets the name of the dataset with its number of entries.
func (l Log) Title() string {
	return fmt.Sprintf("log-%d", len(l.Entries))
}

// Checksum folds every field of the dataset into a checksum.
func (l Log) Checksum() uint64 {
	h := Mix(Seed, uint64(len(l.Entries)))
	for _, entry := range l.Entries {
		h = Mix(h, uint64(entry.Timestamp))
		h = MixText(h, entry.Address)
		h = MixText(h, entry.Method)
		h = MixText(h, entry.Path)
		h = Mix(h, uint64(entry.Status))
		h = Mix(h, uint64(entry.Size))
		h = MixText(h, entry.UserAgent)
	}
	return h
}

// ReadOne mixes the status of a late entry with the length of its path.
func (l Log) ReadOne() uint64 {
	entry := l.Entries[ReadIndex(len(l.Entries))]
	return Mix(uint64(entry.Status), uint64(len(entry.Path)))
}
