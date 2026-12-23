package protopacket

import (
	"encoding/binary"
	"math"
	"math/bits"
	"slices"
	"sort"
)

// the layout of the header of a message
const (
	bitTags      = 64
	bitsOffset   = 2
	highTagsFrom = 10
)

// MessageWriter writes the fields of a message in tag order, with its unknown fields among them.
type MessageWriter struct {
	e       *Encoder
	unknown UnknownFields
	next    int
	start   int
	ends    int
	count   int
	index   int
}

// Message starts a message with the tags of its present fields, in increasing order.
//
// The unknown fields are written among them.
// It fails for an unknown field of the tag 0, of a tag out of order, or of the tag of a field.
func (e *Encoder) Message(tags []uint16, unknown UnknownFields) MessageWriter {
	w := MessageWriter{e: e, unknown: unknown, start: len(e.buf)}
	var low uint64
	high := 0
	i, j := 0, 0
	previous := uint16(0)
	for i < len(tags) || j < len(unknown) {
		var tag uint16
		if j == len(unknown) || i < len(tags) && tags[i] < unknown[j].Tag {
			tag = tags[i]
			i++
		} else {
			tag = unknown[j].Tag
			j++
			if tag <= previous || i < len(tags) && tags[i] == tag {
				e.Fail(ErrInvalidMessage)
				return w
			}
		}
		previous = tag
		if tag <= bitTags {
			low |= 1 << (tag - 1)
		} else {
			high++
		}
	}
	w.count = bits.OnesCount64(low) + high
	if w.count == 0 {
		return w
	}
	e.Uint16(uint16(high))
	e.Uint64(low)
	if high > 0 {
		i, j = 0, 0
		for i < len(tags) || j < len(unknown) {
			if j == len(unknown) || i < len(tags) && tags[i] < unknown[j].Tag {
				if tags[i] > bitTags {
					e.Uint16(tags[i])
				}
				i++
			} else {
				if unknown[j].Tag > bitTags {
					e.Uint16(unknown[j].Tag)
				}
				j++
			}
		}
	}
	w.ends = e.Reserve(4 * (w.count - 1))
	return w
}

// Field starts the value of the present field with the tag, after the unknown fields before it.
func (w *MessageWriter) Field(tag uint16) {
	for w.next < len(w.unknown) && w.unknown[w.next].Tag < tag {
		w.value()
		w.e.Bytes(w.unknown[w.next].Value)
		w.next++
	}
	w.value()
}

// End writes the unknown fields after the last present field, and checks the length.
func (w *MessageWriter) End() {
	for w.next < len(w.unknown) {
		w.value()
		w.e.Bytes(w.unknown[w.next].Value)
		w.next++
	}
	w.e.Limit(w.start)
}

// value starts the next value, which ends the one before it.
func (w *MessageWriter) value() {
	if w.index > 0 && w.index < w.count {
		w.e.End(w.ends, w.index-1)
	}
	w.index++
}

// MessageReader reads the fields of an encoded message in tag order.
type MessageReader struct {
	b     []byte
	bits  uint64
	low   int
	count int
	ends  int
	index int
	tag   uint16
	start int
	value []byte
	err   error
}

// NewMessageReader checks the header of the encoded message, with the levels left for it.
func NewMessageReader(b []byte, levels int) (MessageReader, error) {
	r := MessageReader{b: b}
	if levels <= 0 {
		return r, ErrNestedTooDeep
	}
	if len(b) == 0 {
		return r, nil
	}
	if len(b) < highTagsFrom {
		return r, tooShort(highTagsFrom, len(b))
	}
	if len(b) > math.MaxUint32 {
		return r, ErrTooLarge
	}
	high := int(binary.LittleEndian.Uint16(b))
	if high > math.MaxUint16-bitTags {
		return r, ErrInvalidMessage
	}
	r.bits = binary.LittleEndian.Uint64(b[bitsOffset:])
	r.low = bits.OnesCount64(r.bits)
	r.count = r.low + high
	if r.count == 0 {
		return r, ErrInvalidMessage
	}
	r.ends = highTagsFrom + 2*high
	r.start = r.ends + 4*(r.count-1)
	if len(b) < r.start {
		return r, tooShort(r.start, len(b))
	}
	return r, nil
}

// Next reads the next field, and gets false at the end or when the message isn't valid.
func (r *MessageReader) Next() bool {
	if r.index == r.count || r.err != nil {
		return false
	}
	var tag uint16
	if r.bits != 0 {
		tag = uint16(bits.TrailingZeros64(r.bits)) + 1
		r.bits &= r.bits - 1
	} else {
		tag = binary.LittleEndian.Uint16(r.b[highTagsFrom+2*(r.index-r.low):])
		if tag <= max(r.tag, bitTags) {
			r.err = ErrInvalidMessage
			return false
		}
	}
	end := uint64(len(r.b))
	if r.index+1 < r.count {
		end = uint64(r.ends) + uint64(binary.LittleEndian.Uint32(r.b[r.ends+4*r.index:]))
	}
	if end < uint64(r.start) || end > uint64(len(r.b)) {
		r.err = ErrInvalidEnd
		return false
	}
	r.value = r.b[r.start:end]
	r.tag = tag
	r.start = int(end)
	r.index++
	return true
}

// Tag gets the tag of the field.
func (r *MessageReader) Tag() uint16 {
	return r.tag
}

// Value gets the bytes of the value of the field.
func (r *MessageReader) Value() []byte {
	return r.value
}

// Unknown gets the field as an unknown field, with a copy of its bytes.
func (r *MessageReader) Unknown() UnknownField {
	return UnknownField{Tag: r.tag, Value: append([]byte{}, r.value...)}
}

// Err gets the error that stopped reading the message.
func (r *MessageReader) Err() error {
	return r.err
}

// MessageField gets the value of the field with the tag of an encoded message that was checked.
//
// The field is found by the bits of the low tags, or by a binary search of the high tags.
func MessageField(b []byte, tag uint16) ([]byte, bool) {
	if len(b) == 0 {
		return nil, false
	}
	high := int(binary.LittleEndian.Uint16(b))
	present := binary.LittleEndian.Uint64(b[bitsOffset:])
	low := bits.OnesCount64(present)
	var index int
	if tag <= bitTags {
		if present>>(tag-1)&1 == 0 {
			return nil, false
		}
		index = bits.OnesCount64(present & (1<<(tag-1) - 1))
	} else {
		i := sort.Search(high, func(i int) bool {
			return binary.LittleEndian.Uint16(b[highTagsFrom+2*i:]) >= tag
		})
		if i == high || binary.LittleEndian.Uint16(b[highTagsFrom+2*i:]) != tag {
			return nil, false
		}
		index = low + i
	}
	value := Element(b[highTagsFrom+2*high:], low+high, index)
	return value[:len(value):len(value)], true
}

// ReadUnknownFields gets the fields of a checked message whose tags aren't known.
//
// The known tags are in increasing order, and the values are the bytes of the message.
func ReadUnknownFields(b []byte, known ...uint16) UnknownFields {
	var fields UnknownFields
	r, _ := NewMessageReader(b, MaxLevels)
	for r.Next() {
		if _, ok := slices.BinarySearch(known, r.tag); !ok {
			fields = append(fields, UnknownField{Tag: r.tag, Value: ReadBytes(r.value)})
		}
	}
	return fields
}

// SetField sets the value of the field with the tag of a checked message, or removes the field.
//
// The value is copied in place when the field has a value of its size.
// Else the message is written again around it.
func SetField(b []byte, tag uint16, value []byte, present bool) ([]byte, error) {
	old, ok := MessageField(b, tag)
	switch {
	case ok && present && len(old) == len(value):
		copy(old, value)
		return b, nil
	case !ok && !present:
		return b, nil
	}
	fields := make(UnknownFields, 0, 8)
	r, _ := NewMessageReader(b, MaxLevels)
	for r.Next() {
		if r.tag > tag && present {
			fields = append(fields, UnknownField{Tag: tag, Value: value})
			present = false
		}
		if r.tag != tag {
			fields = append(fields, UnknownField{Tag: r.tag, Value: r.value})
		}
	}
	if present {
		fields = append(fields, UnknownField{Tag: tag, Value: value})
	}
	e := NewEncoder(make([]byte, 0, len(b)+len(value)))
	w := e.Message(nil, fields)
	w.End()
	return e.Finish(b)
}
