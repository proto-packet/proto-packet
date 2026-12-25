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

// noTag is a number above every tag.
const noTag = math.MaxUint16 + 1

// MessageWriter writes the fields of a message in tag order, with its unknown fields among them.
type MessageWriter struct {
	e       *Encoder
	unknown UnknownFields
	start   int
	ends    int
	end     int
}

// Start starts a message with the tags of its present fields and its unknown fields.
//
// Each tag up to 64 is a bit of the low tags. The high tags are in increasing order.
// It fails for an unknown field of the tag 0, of a tag out of order, or of the tag of a field.
func (w *MessageWriter) Start(e *Encoder, low uint64, high []uint16, unknown UnknownFields) {
	*w = MessageWriter{e: e, start: len(e.buf)}
	var highUnknown UnknownFields
	if len(unknown) != 0 {
		if added, rest, ok := unknown.split(low); ok {
			low |= added
			highUnknown = rest
			w.unknown = unknown
		} else {
			e.Fail(ErrInvalidMessage)
		}
	}
	highCount := len(high) + len(highUnknown)
	count := bits.OnesCount64(low) + highCount
	if count == 0 {
		return
	}
	w.ends = w.start + highTagsFrom + 2*highCount
	w.end = w.ends - 4
	e.Reserve(w.ends - w.start + 4*(count-1))
	header := e.buf[w.start:w.ends]
	binary.LittleEndian.PutUint16(header, uint16(highCount))
	binary.LittleEndian.PutUint64(header[bitsOffset:], low)
	tags := header[highTagsFrom:]
	for _, field := range highUnknown {
		for len(high) != 0 && high[0] <= field.Tag {
			if high[0] == field.Tag {
				e.Fail(ErrInvalidMessage)
			}
			binary.LittleEndian.PutUint16(tags, high[0])
			tags = tags[2:]
			high = high[1:]
		}
		binary.LittleEndian.PutUint16(tags, field.Tag)
		tags = tags[2:]
	}
	for i, tag := range high {
		binary.LittleEndian.PutUint16(tags[2*i:], tag)
	}
}

// split gets the bits of the low tags, and the fields with high tags.
//
// It fails for the tag 0, for a tag out of order, and for a low tag that is present.
func (f UnknownFields) split(present uint64) (low uint64, high UnknownFields, ok bool) {
	previous := uint16(0)
	lowCount := 0
	for _, field := range f {
		if field.Tag <= previous {
			return 0, nil, false
		}
		previous = field.Tag
		if field.Tag <= bitTags {
			low |= 1 << (field.Tag - 1)
			lowCount++
		}
	}
	return low, f[lowCount:], low&present == 0
}

// Field starts the value of the present field with the tag, after the unknown fields before it.
func (w *MessageWriter) Field(tag uint16) {
	if len(w.unknown) != 0 {
		w.unknownFields(uint32(tag))
	}
	w.value()
}

// End writes the unknown fields after the last present field, and checks the length.
func (w *MessageWriter) End() {
	if len(w.unknown) != 0 {
		w.unknownFields(noTag)
	}
	w.e.Limit(w.start)
}

// unknownFields writes the next unknown fields with tags before the tag.
func (w *MessageWriter) unknownFields(tag uint32) {
	for len(w.unknown) != 0 && uint32(w.unknown[0].Tag) < tag {
		w.value()
		w.e.Bytes(w.unknown[0].Value)
		w.unknown = w.unknown[1:]
	}
}

// value starts the next value, which ends the one before it.
//
// No end is above the length of the message, and End checks the length.
func (w *MessageWriter) value() {
	if w.end >= w.ends {
		binary.LittleEndian.PutUint32(w.e.buf[w.end:], uint32(len(w.e.buf)-w.ends))
	}
	w.end += 4
}

// MessageReader reads the fields of an encoded message in tag order.
//
// Read reads the fields of the schema, and Finish reads the rest.
// There is no next field after an error, and Finish gets the error.
type MessageReader struct {
	b       []byte
	unknown *UnknownFields
	low     uint64
	tag     uint32
	tags    int
	ends    int
	end     int
	first   int
	start   int
	err     error
}

// Start checks the header of the encoded message, with the levels left for it.
//
// The fields that Read passes are added to the unknown fields, unless they are nil.
func (r *MessageReader) Start(b []byte, levels int, unknown *UnknownFields) error {
	r.tag = noTag
	if levels <= 0 {
		return ErrNestedTooDeep
	}
	if len(b) == 0 {
		return nil
	}
	if len(b) < highTagsFrom {
		return tooShort(highTagsFrom, len(b))
	}
	if len(b) > math.MaxUint32 {
		return ErrTooLarge
	}
	high := int(binary.LittleEndian.Uint16(b))
	if high > math.MaxUint16-bitTags {
		return ErrInvalidMessage
	}
	low := binary.LittleEndian.Uint64(b[bitsOffset:])
	count := bits.OnesCount64(low) + high
	if count == 0 {
		return ErrInvalidMessage
	}
	ends := highTagsFrom + 2*high
	first := ends + 4*(count-1)
	if len(b) < first {
		return tooShort(first, len(b))
	}
	r.b = b
	r.unknown = unknown
	r.low = low
	r.tags = highTagsFrom
	r.ends = ends
	r.end = ends
	r.first = first
	r.start = first
	r.advance(bitTags)
	return nil
}

// Next gets the tag of the next field, or a number above every tag when there is none.
//
// It gets 0 for a tag that isn't above the one before it. Reading that field fails.
func (r *MessageReader) Next() uint32 {
	return r.tag
}

// Read reads the value of the field with the tag, and gets whether it is present.
//
// The tags are read in increasing order. The fields before the tag are unknown.
func (r *MessageReader) Read(tag uint16) ([]byte, bool) {
	if r.tag != uint32(tag) && !r.skip(tag) {
		return nil, false
	}
	start, end := r.start, len(r.b)
	if r.end < r.first {
		end = r.ends + int(binary.LittleEndian.Uint32(r.b[r.end:]))
		r.end += 4
	}
	if end < start || end > len(r.b) {
		r.fail(ErrInvalidEnd)
		return nil, false
	}
	r.start = end
	r.advance(tag)
	return r.b[start:end], true
}

// advance moves to the tag of the next field, or to 0 when it isn't above the previous one.
func (r *MessageReader) advance(previous uint16) {
	switch {
	case r.low != 0:
		r.tag = uint32(bits.TrailingZeros64(r.low)) + 1
		r.low &= r.low - 1
	case r.tags < r.ends:
		r.tag = uint32(binary.LittleEndian.Uint16(r.b[r.tags:]))
		r.tags += 2
		if r.tag <= max(uint32(previous), bitTags) {
			r.tag = 0
		}
	default:
		r.tag = noTag
	}
}

// skip reads the fields before the one with the tag as unknown, and gets whether it is next.
func (r *MessageReader) skip(tag uint16) bool {
	for r.tag < uint32(tag) {
		r.keep()
	}
	return r.tag == uint32(tag)
}

// keep reads the next field, and adds it to the unknown fields with a copy of its bytes.
func (r *MessageReader) keep() {
	if tag, value, ok := r.next(); ok && r.unknown != nil {
		*r.unknown = append(*r.unknown, UnknownField{Tag: tag, Value: append([]byte{}, value...)})
	}
}

// next reads the next field, and gets false at the end or when the message isn't valid.
func (r *MessageReader) next() (tag uint16, value []byte, ok bool) {
	switch r.tag {
	case noTag:
	case 0:
		r.fail(ErrInvalidMessage)
	default:
		tag = uint16(r.tag)
		value, ok = r.Read(tag)
	}
	return
}

// fail ends the reading with the error.
func (r *MessageReader) fail(err error) {
	r.tag = noTag
	r.err = err
}

// Finish reads the unknown fields after the last field, and gets the error that ended the reading.
func (r *MessageReader) Finish() error {
	for r.tag != noTag {
		r.keep()
	}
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
	var r MessageReader
	r.Start(b, MaxLevels, nil)
	for tag, value, ok := r.next(); ok; tag, value, ok = r.next() {
		if _, ok := slices.BinarySearch(known, tag); !ok {
			fields = append(fields, UnknownField{Tag: tag, Value: ReadBytes(value)})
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
	var r MessageReader
	r.Start(b, MaxLevels, nil)
	for t, v, ok := r.next(); ok; t, v, ok = r.next() {
		if t > tag && present {
			fields = append(fields, UnknownField{Tag: tag, Value: value})
			present = false
		}
		if t != tag {
			fields = append(fields, UnknownField{Tag: t, Value: v})
		}
	}
	if present {
		fields = append(fields, UnknownField{Tag: tag, Value: value})
	}
	e := NewEncoder(make([]byte, 0, len(b)+len(value)))
	var w MessageWriter
	w.Start(&e, 0, nil, fields)
	w.End()
	return e.Finish(b)
}
