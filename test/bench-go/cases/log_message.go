package cases

import (
	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
	"github.com/proto-packet/proto-packet/test/bench-go/schema/pp_message/log"
)

// logMessage creates the case of the log dataset as messages.
func logMessage(data model.Log) Case {
	entry := func(entry model.LogEntry) log.LogEntry {
		return log.LogEntry{
			Timestamp: protopacket.Some(protopacket.Millitime(entry.Timestamp)),
			Address:   protopacket.Some(entry.Address),
			Method:    protopacket.Some(entry.Method),
			Path:      protopacket.Some(entry.Path),
			Status:    protopacket.Some(entry.Status),
			Size:      protopacket.Some(entry.Size),
			UserAgent: protopacket.Some(entry.UserAgent),
		}
	}
	return newCase(data, flavour[model.Log, log.Log, log.LogRef]{
		name: "message",
		native: func(data model.Log) log.Log {
			return log.Log{Entries: protopacket.Some(mapSlice(data.Entries, entry))}
		},
		builder: func(data model.Log) protopacket.Encodable {
			return &log.LogBuilder{Entries: protopacket.Some(protopacket.MapList(data.Entries, entry))}
		},
		ref: log.NewLogRef,
		sum: func(r log.LogRef) uint64 {
			entries := r.Entries().Value
			h := model.Mix(model.Seed, uint64(entries.Len()))
			for _, entry := range entries.All() {
				h = model.Mix(h, uint64(entry.Timestamp().Value))
				h = model.MixText(h, entry.Address().Value)
				h = model.MixText(h, entry.Method().Value)
				h = model.MixText(h, entry.Path().Value)
				h = model.Mix(h, uint64(entry.Status().Value))
				h = model.Mix(h, uint64(entry.Size().Value))
				h = model.MixText(h, entry.UserAgent().Value)
			}
			return h
		},
		one: func(r log.LogRef) uint64 {
			entries := r.Entries().Value
			entry := entries.At(model.ReadIndex(entries.Len()))
			return model.Mix(uint64(entry.Status().Value), uint64(len(entry.Path().Value)))
		},
	})
}
