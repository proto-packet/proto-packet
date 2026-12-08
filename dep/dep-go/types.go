package protopacket

import (
	"math/bits"
	"time"
)

// Option is a value that can be absent.
type Option[T any] struct {
	// Value is the value, which is ignored when it is absent.
	Value T

	// Valid is true when the value is present.
	Valid bool
}

// Some creates a present value.
func Some[T any](value T) Option[T] {
	return Option[T]{Value: value, Valid: true}
}

// None creates an absent value.
func None[T any]() Option[T] {
	return Option[T]{}
}

// Get gets the value & whether it is present.
func (o Option[T]) Get() (T, bool) {
	if !o.Valid {
		var zero T
		return zero, false
	}
	return o.Value, true
}

// Or gets the value, or the fallback when it is absent.
func (o Option[T]) Or(fallback T) T {
	if !o.Valid {
		return fallback
	}
	return o.Value
}

// Entry is an entry of a map whose keys Go can't compare, such as lists or structs with lists.
type Entry[K, V any] struct {
	// Key is the key.
	Key K

	// Value is the value.
	Value V
}

// UnknownField is a field of a message that the schema of the reader doesn't have.
type UnknownField struct {
	// Tag is the tag number.
	Tag uint16

	// Value is the encoded value, which is written back as it is.
	Value []byte
}

// UnknownFields are the unknown fields of a message, in increasing tag order.
type UnknownFields []UnknownField

// Uint128 is a u128.
type Uint128 struct {
	// Hi is the most significant half.
	Hi uint64

	// Lo is the least significant half.
	Lo uint64
}

// Uint128From creates a u128 with the value.
func Uint128From(value uint64) Uint128 {
	return Uint128{Lo: value}
}

// Compare compares the value with another.
func (u Uint128) Compare(other Uint128) int {
	if u.Hi != other.Hi {
		return compareOrdered(u.Hi, other.Hi)
	}
	return compareOrdered(u.Lo, other.Lo)
}

// String gets the decimal text of the value.
func (u Uint128) String() string {
	return string(appendUint128(nil, u.Hi, u.Lo))
}

// ParseUint128 parses decimal text, with an optional '+' sign.
func ParseUint128(text string) (Uint128, bool) {
	if len(text) > 0 && text[0] == '+' {
		text = text[1:]
	}
	hi, lo, ok := parseUint128(text)
	return Uint128{Hi: hi, Lo: lo}, ok
}

// Int128 is an i128, in two's complement.
type Int128 struct {
	// Hi is the most significant half, with the sign.
	Hi int64

	// Lo is the least significant half.
	Lo uint64
}

// Int128From creates an i128 with the value.
func Int128From(value int64) Int128 {
	return Int128{Hi: value >> 63, Lo: uint64(value)}
}

// Compare compares the value with another.
func (i Int128) Compare(other Int128) int {
	if i.Hi != other.Hi {
		return compareOrdered(i.Hi, other.Hi)
	}
	return compareOrdered(i.Lo, other.Lo)
}

// String gets the decimal text of the value.
func (i Int128) String() string {
	if i.Hi >= 0 {
		return string(appendUint128(nil, uint64(i.Hi), i.Lo))
	}
	lo, borrow := bits.Sub64(0, i.Lo, 0)
	hi, _ := bits.Sub64(0, uint64(i.Hi), borrow)
	return string(appendUint128([]byte{'-'}, hi, lo))
}

// ParseInt128 parses decimal text, with an optional '+' or '-' sign.
func ParseInt128(text string) (Int128, bool) {
	negative := false
	if len(text) > 0 && (text[0] == '+' || text[0] == '-') {
		negative = text[0] == '-'
		text = text[1:]
	}
	hi, lo, ok := parseUint128(text)
	if !ok {
		return Int128{}, false
	}
	if !negative {
		return Int128{Hi: int64(hi), Lo: lo}, hi>>63 == 0
	}
	if hi > 1<<63 || hi == 1<<63 && lo != 0 {
		return Int128{}, false
	}
	lo, borrow := bits.Sub64(0, lo, 0)
	hi, _ = bits.Sub64(0, hi, borrow)
	return Int128{Hi: int64(hi), Lo: lo}, true
}

// appendUint128 appends the decimal text of the value with the halves.
func appendUint128(text []byte, hi, lo uint64) []byte {
	const chunk = 10_000_000_000_000_000_000
	var digits [40]byte
	end := len(digits)
	for {
		var rem uint64
		hi, rem = bits.Div64(0, hi, chunk)
		lo, rem = bits.Div64(rem, lo, chunk)
		for i := 0; i < 19; i++ {
			end--
			digits[end] = byte('0' + rem%10)
			rem /= 10
			if hi == 0 && lo == 0 && rem == 0 {
				return append(text, digits[end:]...)
			}
		}
	}
}

// parseUint128 parses decimal digits, with leading zeros allowed.
func parseUint128(text string) (hi, lo uint64, ok bool) {
	if text == "" {
		return 0, 0, false
	}
	for _, c := range []byte(text) {
		if c < '0' || c > '9' {
			return 0, 0, false
		}
		hiTen, loTen := bits.Mul64(lo, 10)
		top, hiMul := bits.Mul64(hi, 10)
		if top != 0 {
			return 0, 0, false
		}
		var carry uint64
		hi, carry = bits.Add64(hiMul, hiTen, 0)
		if carry != 0 {
			return 0, 0, false
		}
		lo, carry = bits.Add64(loTen, uint64(c-'0'), 0)
		hi, carry = bits.Add64(hi, 0, carry)
		if carry != 0 {
			return 0, 0, false
		}
	}
	return hi, lo, true
}

// UUID is a uuid, in the big-endian byte order of RFC 9562.
type UUID [16]byte

// String gets the hyphenated lowercase text of the uuid.
func (u UUID) String() string {
	return string(appendUUID(nil, u))
}

// ParseUUID parses the text of a uuid: hyphenated, simple, braced or a URN, in any case.
func ParseUUID(text string) (UUID, bool) {
	switch {
	case len(text) == 45 && text[:9] == "urn:uuid:":
		text = text[9:]
	case len(text) == 38 && text[0] == '{' && text[37] == '}':
		text = text[1:37]
	}
	var u UUID
	switch len(text) {
	case 32:
		for i := range u {
			hi, lo := fromHex(text[2*i]), fromHex(text[2*i+1])
			if hi > 15 || lo > 15 {
				return UUID{}, false
			}
			u[i] = hi<<4 | lo
		}
		return u, true
	case 36:
		at := 0
		for i := range u {
			if i == 4 || i == 6 || i == 8 || i == 10 {
				if text[at] != '-' {
					return UUID{}, false
				}
				at++
			}
			hi, lo := fromHex(text[at]), fromHex(text[at+1])
			if hi > 15 || lo > 15 {
				return UUID{}, false
			}
			u[i] = hi<<4 | lo
			at += 2
		}
		return u, true
	default:
		return UUID{}, false
	}
}

// fromHex gets the value of a hex digit, or 255 when it isn't one.
func fromHex(c byte) byte {
	switch {
	case c >= '0' && c <= '9':
		return c - '0'
	case c >= 'a' && c <= 'f':
		return c - 'a' + 10
	case c >= 'A' && c <= 'F':
		return c - 'A' + 10
	default:
		return 255
	}
}

// appendUUID appends the hyphenated lowercase text of the uuid.
func appendUUID(text []byte, u UUID) []byte {
	const digits = "0123456789abcdef"
	for i, b := range u {
		if i == 4 || i == 6 || i == 8 || i == 10 {
			text = append(text, '-')
		}
		text = append(text, digits[b>>4], digits[b&15])
	}
	return text
}

// Date is a date, as the days since 1970-01-01.
type Date int32

// String gets the ISO 8601 text of the date, with a sign & at least 4 year digits outside 0–9999.
func (d Date) String() string {
	return string(appendDate(nil, d))
}

// Time gets the start of the date in UTC.
func (d Date) Time() time.Time {
	return time.Unix(int64(d)*86_400, 0).UTC()
}

// DateOf gets the date of the time, in the time's location.
func DateOf(t time.Time) Date {
	year, month, day := t.Date()
	return Date(daysFromCivil(int64(year), int64(month), int64(day)))
}

// ParseDate parses the text that String writes.
func ParseDate(text string) (Date, bool) {
	return parseDate(text)
}

// Nanotime is a time, as the nanoseconds since the Unix epoch.
type Nanotime int64

// Time gets the time in UTC.
func (t Nanotime) Time() time.Time {
	return time.Unix(0, int64(t)).UTC()
}

// NanotimeOf gets the nanotime of the time.
func NanotimeOf(t time.Time) Nanotime {
	return Nanotime(t.UnixNano())
}

// Microtime is a time, as the microseconds since the Unix epoch.
type Microtime int64

// Time gets the time in UTC.
func (t Microtime) Time() time.Time {
	return time.UnixMicro(int64(t)).UTC()
}

// MicrotimeOf gets the microtime of the time.
func MicrotimeOf(t time.Time) Microtime {
	return Microtime(t.UnixMicro())
}

// Millitime is a time, as the milliseconds since the Unix epoch.
type Millitime int64

// Time gets the time in UTC.
func (t Millitime) Time() time.Time {
	return time.UnixMilli(int64(t)).UTC()
}

// MillitimeOf gets the millitime of the time.
func MillitimeOf(t time.Time) Millitime {
	return Millitime(t.UnixMilli())
}

// Duration is a duration in nanoseconds.
type Duration = time.Duration

// TimeOfDay is a time of day, as the nanoseconds since midnight.
type TimeOfDay uint64

// Day is the length of a day, which no time of day reaches.
const Day TimeOfDay = 86_400_000_000_000

// TimeOfDayOf creates a time of day, or fails when a part is out of its range.
func TimeOfDayOf(hour, minute, second, nanosecond int) (TimeOfDay, bool) {
	if hour < 0 || hour > 23 || minute < 0 || minute > 59 || second < 0 || second > 59 ||
		nanosecond < 0 || nanosecond > 999_999_999 {
		return 0, false
	}
	seconds := TimeOfDay(hour*3600 + minute*60 + second)
	return seconds*1_000_000_000 + TimeOfDay(nanosecond), true
}

// String gets the ISO 8601 text of the time, with a fraction of a second only when it isn't 0.
func (t TimeOfDay) String() string {
	return string(appendTimeOfDay(nil, t))
}

// ParseTimeOfDay parses the text that String writes, with 1 to 9 digits of a fraction.
func ParseTimeOfDay(text string) (TimeOfDay, bool) {
	return parseTimeOfDay(text)
}

// Bitset is a list of bits, stored in its encoding.
type Bitset struct {
	// encoded is the bits from the least significant bit of the first byte, then a 1 bit.
	encoded string
}

// NewBitset creates a bitset with the bits.
func NewBitset(bits ...bool) Bitset {
	return Bitset{encoded: string(appendBits(nil, bits, true))}
}

// Len gets the number of bits.
func (b Bitset) Len() int {
	if b.encoded == "" {
		return 0
	}
	return 8*len(b.encoded) - bits.LeadingZeros8(b.encoded[len(b.encoded)-1]) - 1
}

// Get gets the bit at the index, which must be less than Len.
func (b Bitset) Get(index int) bool {
	if index < 0 || index >= b.Len() {
		panic("protopacket: bitset index out of range")
	}
	return b.encoded[index/8]>>(index%8)&1 == 1
}

// Bits gets the bits.
func (b Bitset) Bits() []bool {
	bits := make([]bool, b.Len())
	for i := range bits {
		bits[i] = b.encoded[i/8]>>(i%8)&1 == 1
	}
	return bits
}

// Compare compares the bits from the first, & then the lengths.
func (b Bitset) Compare(other Bitset) int {
	n := min(b.Len(), other.Len())
	for i := 0; i < n; i++ {
		x, y := b.encoded[i/8]>>(i%8)&1, other.encoded[i/8]>>(i%8)&1
		if x != y {
			return compareOrdered(x, y)
		}
	}
	return compareOrdered(b.Len(), other.Len())
}

// appendBits appends the bits, from the least significant bit of each byte, & the end bit.
//
// With no end bit, the last byte is padded with 0 bits. No bits are no bytes either way.
func appendBits(buf []byte, bits []bool, marker bool) []byte {
	if len(bits) == 0 {
		return buf
	}
	var current byte
	n := uint(0)
	for _, bit := range bits {
		if bit {
			current |= 1 << n
		}
		n++
		if n == 8 {
			buf = append(buf, current)
			current, n = 0, 0
		}
	}
	if marker {
		return append(buf, current|1<<n)
	}
	if n > 0 {
		buf = append(buf, current)
	}
	return buf
}
