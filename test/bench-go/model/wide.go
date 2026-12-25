package model

import (
	"fmt"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// Wide is a record of 32 optional fields, with some of them present.
type Wide struct {
	Fields [32]protopacket.Option[uint32]

	// The number of fields that are present.
	Present int

	// If the fields have the tags from 101 to 132, in place of the ones from 1 to 32.
	HighTags bool
}

// NewWide creates the dataset with 2, 8 or 32 of its fields present.
func NewWide(present int, highTags bool) Wide {
	var indexes []int
	switch present {
	case 2:
		indexes = []int{4, 19}
	case 8:
		indexes = []int{1, 2, 6, 10, 11, 19, 26, 30}
	default:
		for i := range 32 {
			indexes = append(indexes, i)
		}
	}
	w := Wide{Present: len(indexes), HighTags: highTags}
	for _, i := range indexes {
		w.Fields[i] = protopacket.Some(uint32(i+1) * 1_000_003)
	}
	return w
}

// Title gets the name of the dataset with its number of present fields.
func (w Wide) Title() string {
	if w.HighTags {
		return fmt.Sprintf("high-%d", w.Present)
	}
	return fmt.Sprintf("wide-%d", w.Present)
}

// Checksum folds every field of the dataset into a checksum.
func (w Wide) Checksum() uint64 {
	return MixOptions(w.Fields)
}

// ReadOne gets the value of the 20th field.
func (w Wide) ReadOne() uint64 {
	return uint64(w.Fields[19].Value)
}

// MixOptions folds the 32 fields into a checksum.
func MixOptions(fields [32]protopacket.Option[uint32]) uint64 {
	h := Seed
	for _, field := range fields {
		h = MixOption(h, field)
	}
	return h
}
