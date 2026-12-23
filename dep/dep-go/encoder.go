package protopacket

import (
	"encoding/binary"
	"math"
	"unicode/utf8"
)

// MaxLevels is the most levels a value nests: a struct, a message or a variant is a level.
const MaxLevels = 64

// canonical NaNs, the only NaNs of the format.
const (
	nan32 uint32 = 0x7FC0_0000
	nan64 uint64 = 0x7FF8_0000_0000_0000
)

// Encoder appends the encoding of values to a buffer.
//
// The first error is kept and returned by Finish, and the writes after it are of no use.
type Encoder struct {
	buf    []byte
	err    error
	levels int
}

// NewEncoder creates an encoder that appends to the buffer.
func NewEncoder(buf []byte) Encoder {
	return Encoder{buf: buf, levels: MaxLevels}
}

// Finish gets the buffer, or the original buffer and the first error.
func (e *Encoder) Finish(original []byte) ([]byte, error) {
	if e.err != nil {
		return original, e.err
	}
	return e.buf, nil
}

// Len gets the length of the buffer.
func (e *Encoder) Len() int {
	return len(e.buf)
}

// Fail keeps the error, unless there is one already.
func (e *Encoder) Fail(err error) {
	if e.err == nil {
		e.err = err
	}
}

// Err gets the first error.
func (e *Encoder) Err() error {
	return e.err
}

// Enter enters a level, or fails when there are none left or the encoder failed.
func (e *Encoder) Enter() bool {
	if e.err != nil {
		return false
	}
	if e.levels == 0 {
		e.Fail(ErrNestedTooDeep)
		return false
	}
	e.levels--
	return true
}

// Exit exits the level that Enter entered.
func (e *Encoder) Exit() {
	e.levels++
}

// Bool writes a bool as a byte.
func (e *Encoder) Bool(v bool) {
	e.buf = append(e.buf, Bit(v, 0))
}

// Uint8 writes a u8.
func (e *Encoder) Uint8(v uint8) {
	e.buf = append(e.buf, v)
}

// Uint16 writes a u16.
func (e *Encoder) Uint16(v uint16) {
	e.buf = binary.LittleEndian.AppendUint16(e.buf, v)
}

// Uint32 writes a u32.
func (e *Encoder) Uint32(v uint32) {
	e.buf = binary.LittleEndian.AppendUint32(e.buf, v)
}

// Uint64 writes a u64.
func (e *Encoder) Uint64(v uint64) {
	e.buf = binary.LittleEndian.AppendUint64(e.buf, v)
}

// Uint128 writes a u128.
func (e *Encoder) Uint128(v Uint128) {
	e.buf = binary.LittleEndian.AppendUint64(e.buf, v.Lo)
	e.buf = binary.LittleEndian.AppendUint64(e.buf, v.Hi)
}

// Int8 writes an i8.
func (e *Encoder) Int8(v int8) {
	e.buf = append(e.buf, byte(v))
}

// Int16 writes an i16.
func (e *Encoder) Int16(v int16) {
	e.buf = binary.LittleEndian.AppendUint16(e.buf, uint16(v))
}

// Int32 writes an i32.
func (e *Encoder) Int32(v int32) {
	e.buf = binary.LittleEndian.AppendUint32(e.buf, uint32(v))
}

// Int64 writes an i64.
func (e *Encoder) Int64(v int64) {
	e.buf = binary.LittleEndian.AppendUint64(e.buf, uint64(v))
}

// Int128 writes an i128.
func (e *Encoder) Int128(v Int128) {
	e.buf = binary.LittleEndian.AppendUint64(e.buf, v.Lo)
	e.buf = binary.LittleEndian.AppendUint64(e.buf, uint64(v.Hi))
}

// Float32 writes an f32, with any NaN as the canonical one and -0.0 as 0.0.
func (e *Encoder) Float32(v float32) {
	e.buf = binary.LittleEndian.AppendUint32(e.buf, float32Bits(v))
}

// Float64 writes an f64, with any NaN as the canonical one and -0.0 as 0.0.
func (e *Encoder) Float64(v float64) {
	e.buf = binary.LittleEndian.AppendUint64(e.buf, float64Bits(v))
}

// Float16 writes an f16.
func (e *Encoder) Float16(v Float16) {
	e.buf = binary.LittleEndian.AppendUint16(e.buf, v.bits)
}

// Float128 writes an f128.
func (e *Encoder) Float128(v Float128) {
	e.Uint128(v.bits)
}

// BigInt writes a bigint, as its fewest bytes, where nil is 0.
func (e *Encoder) BigInt(v BigInt) {
	e.buf = appendBigInt(e.buf, v)
}

// Char writes a char, or fails when it isn't a Unicode scalar value.
func (e *Encoder) Char(v rune) {
	if !utf8.ValidRune(v) {
		e.Fail(ErrInvalidChar)
	}
	e.buf = binary.LittleEndian.AppendUint32(e.buf, uint32(v))
}

// UUID writes a uuid.
func (e *Encoder) UUID(v UUID) {
	e.buf = append(e.buf, v[:]...)
}

// String writes a string, or fails when it isn't UTF-8.
func (e *Encoder) String(v string) {
	if !utf8.ValidString(v) {
		e.Fail(ErrInvalidUTF8)
	}
	e.buf = append(e.buf, v...)
}

// Bytes writes the bytes as they are.
func (e *Encoder) Bytes(v []byte) {
	e.buf = append(e.buf, v...)
}

// Bitset writes a bitset.
func (e *Encoder) Bitset(v Bitset) {
	e.buf = append(e.buf, v.encoded...)
}

// BitList writes a list of bool values, which is stored like a bitset.
func (e *Encoder) BitList(v []bool) {
	e.buf = appendBits(e.buf, v, true)
}

// BitArray writes an array of bool values, 8 to a byte.
func (e *Encoder) BitArray(v []bool) {
	e.buf = appendBits(e.buf, v, false)
}

// TimeOfDay writes a time of day, or fails when it is a day or more.
func (e *Encoder) TimeOfDay(v TimeOfDay) {
	if v >= Day {
		e.Fail(ErrInvalidTimeOfDay)
	}
	e.buf = binary.LittleEndian.AppendUint64(e.buf, uint64(v))
}

// Enum writes the tag of an enum, or fails when it is 0.
func (e *Encoder) Enum(v uint16) {
	if v == 0 {
		e.Fail(ErrInvalidEnum)
	}
	e.buf = binary.LittleEndian.AppendUint16(e.buf, v)
}

// Zeros writes n zero bytes.
func (e *Encoder) Zeros(n int) {
	e.buf = append(e.buf, make([]byte, n)...)
}

// Reserve writes n zero bytes to set later, and gets the offset of the first.
func (e *Encoder) Reserve(n int) int {
	offset := len(e.buf)
	e.buf = append(e.buf, make([]byte, n)...)
	return offset
}

// End sets the end with the index of the end list at the offset, to the length of the buffer.
//
// An end is relative to the start of its end list.
func (e *Encoder) End(ends, index int) {
	end := len(e.buf) - ends
	if end > math.MaxUint32 {
		e.Fail(ErrTooLarge)
		return
	}
	binary.LittleEndian.PutUint32(e.buf[ends+4*index:], uint32(end))
}

// Count writes the count of a list, or fails when it doesn't fit a u32.
func (e *Encoder) Count(n int) {
	if n > math.MaxUint32 {
		e.Fail(ErrTooLarge)
	}
	e.buf = binary.LittleEndian.AppendUint32(e.buf, uint32(n))
}

// Limit fails when the value written since the start is longer than a u32 can count.
func (e *Encoder) Limit(start int) {
	if len(e.buf)-start > math.MaxUint32 {
		e.Fail(ErrTooLarge)
	}
}

// Variant writes a variant, or a builder of one, and fails when it has no case.
func (e *Encoder) Variant(v Encodable) {
	if v == nil {
		e.Fail(ErrInvalidVariant)
		return
	}
	v.EncodePacket(e)
}

// Case writes the tag of a variant's case and enters its level, for the value of the case after it.
func (e *Encoder) Case(tag uint16) (start int, ok bool) {
	if !e.Enter() {
		return 0, false
	}
	start = len(e.buf)
	if tag == 0 {
		e.Fail(ErrInvalidVariant)
	}
	e.buf = binary.LittleEndian.AppendUint16(e.buf, tag)
	return start, true
}

// EndCase checks the length of the variant from the start, and exits its level.
func (e *Encoder) EndCase(start int) {
	e.Limit(start)
	e.levels++
}

// Unrecognized writes a case of a variant that the schema doesn't have, with its value as it is.
func (e *Encoder) Unrecognized(tag uint16, value []byte) {
	if start, ok := e.Case(tag); ok {
		e.Bytes(value)
		e.EndCase(start)
	}
}

// Bit gets a byte with the bit at the index set to the bool.
func Bit(v bool, index uint8) byte {
	if v {
		return 1 << index
	}
	return 0
}

// float32Bits gets the bits of an f32, with any NaN as the canonical one and -0.0 as 0.0.
func float32Bits(v float32) uint32 {
	if v != v {
		return nan32
	}
	if v == 0 {
		return 0
	}
	return math.Float32bits(v)
}

// float64Bits gets the bits of an f64, with any NaN as the canonical one and -0.0 as 0.0.
func float64Bits(v float64) uint64 {
	if v != v {
		return nan64
	}
	if v == 0 {
		return 0
	}
	return math.Float64bits(v)
}
