package cases

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_struct/log"
)

// logStruct creates the case of the log dataset as structs.
func logStruct(data model.Log) Case {
	entry := func(entry model.LogEntry) log.LogEntry {
		return log.LogEntry{
			Timestamp: protopacket.Millitime(entry.Timestamp),
			Address:   entry.Address,
			Method:    entry.Method,
			Path:      entry.Path,
			Status:    entry.Status,
			Size:      entry.Size,
			UserAgent: entry.UserAgent,
		}
	}
	return newCase(data, flavour[model.Log, log.Log, log.LogRef]{
		name: "struct",
		native: func(data model.Log) log.Log {
			return log.Log{Entries: mapSlice(data.Entries, entry)}
		},
		builder: func(data model.Log) protopacket.Encodable {
			return &log.LogBuilder{Entries: protopacket.MapList(data.Entries, entry)}
		},
		ref: log.NewLogRef,
		sum: func(r log.LogRef) uint64 {
			entries := r.Entries()
			h := model.Mix(model.Seed, uint64(entries.Len()))
			for _, entry := range entries.All() {
				h = model.Mix(h, uint64(entry.Timestamp()))
				h = model.MixText(h, entry.Address())
				h = model.MixText(h, entry.Method())
				h = model.MixText(h, entry.Path())
				h = model.Mix(h, uint64(entry.Status()))
				h = model.Mix(h, uint64(entry.Size()))
				h = model.MixText(h, entry.UserAgent())
			}
			return h
		},
		one: func(r log.LogRef) uint64 {
			entries := r.Entries()
			entry := entries.At(model.ReadIndex(entries.Len()))
			return model.Mix(uint64(entry.Status()), uint64(len(entry.Path())))
		},
	})
}
