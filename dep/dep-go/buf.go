package protopacket

import (
	"encoding/binary"
	"math"
)

// The writers of the fields of encoded values, which the generated bufs and muts use.

// FieldEncoder creates an encoder of the value of a field, with the level of its packet entered.
func FieldEncoder(buf []byte) *Encoder {
	e := NewEncoder(buf)
	e.Enter()
	return &e
}

// MarshalVariant encodes a variant, or its builder, and fails when it has no case.
func MarshalVariant(v Encodable) ([]byte, error) {
	e := NewEncoder(nil)
	e.Variant(v)
	return e.Finish(nil)
}

// SetBit sets the bit with the index of the byte at the offset.
func SetBit(b []byte, offset int, index uint8, v bool) {
	b[offset] = b[offset]&^(1<<index) | Bit(v, index)
}

// SetTail sets the entry with the index of the tail of an encoded struct that was checked.
//
// The end list is at the offset, with the count of ends.
// The value is copied in place when the entry has its size.
// Else the struct is written again around it.
func SetTail(b []byte, ends, count, index int, value []byte) ([]byte, error) {
	start := 4 * count
	if index > 0 {
		start = int(binary.LittleEndian.Uint32(b[ends+4*(index-1):]))
	}
	end := len(b) - ends
	if index < count {
		end = int(binary.LittleEndian.Uint32(b[ends+4*index:]))
	}
	if len(value) == end-start {
		copy(b[ends+start:], value)
		return b, nil
	}
	size := len(b) - (end - start) + len(value)
	if size > math.MaxUint32 {
		return b, ErrTooLarge
	}
	set := make([]byte, 0, size)
	set = append(set, b[:ends+start]...)
	set = append(set, value...)
	set = append(set, b[ends+end:]...)
	moved := uint32(len(value) - (end - start))
	for i := index; i < count; i++ {
		at := set[ends+4*i:]
		binary.LittleEndian.PutUint32(at, binary.LittleEndian.Uint32(at)+moved)
	}
	return set, nil
}
