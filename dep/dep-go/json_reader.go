package protopacket

import (
	"math"
	"math/big"
	"slices"
	"strconv"
	"unicode/utf16"
	"unicode/utf8"
)

// maxSkipDepth is the most arrays and objects a skipped value nests, like serde_json's limit.
const maxSkipDepth = 128

// JSONReader reads JSON text, in the forms the Rust runtime reads.
//
// The first error is kept and returned by Finish, and the reads after it get zero values.
type JSONReader struct {
	data    []byte
	pos     int
	err     error
	levels  int
	first   bool
	scratch []byte
}

// NewJSONReader creates a reader of the text.
func NewJSONReader(data []byte) JSONReader {
	return JSONReader{data: data, levels: MaxLevels}
}

// Finish checks that only whitespace is left, and gets the first error.
func (r *JSONReader) Finish() error {
	if r.err == nil {
		r.space()
		if r.pos != len(r.data) {
			r.Fail("trailing characters")
		}
	}
	return r.err
}

// Err gets the first error.
func (r *JSONReader) Err() error {
	return r.err
}

// Fail fails with the reason at the current offset, unless it failed already.
func (r *JSONReader) Fail(reason string) {
	if r.err == nil {
		r.err = &JSONError{Offset: r.pos, Reason: reason}
	}
}

// FailWith fails with the error of a value that was decoded, unless it failed already.
func (r *JSONReader) FailWith(err error) {
	if err != nil && r.err == nil {
		r.err = &JSONError{Offset: r.pos, Reason: err.Error()}
	}
}

// Levels gets the levels that are left.
func (r *JSONReader) Levels() int {
	return r.levels
}

// Enter enters a level, or fails when there are none left or the reader failed.
func (r *JSONReader) Enter() bool {
	if r.err != nil {
		return false
	}
	if r.levels == 0 {
		r.FailWith(ErrNestedTooDeep)
		return false
	}
	r.levels--
	return true
}

// Exit exits the level that Enter entered.
func (r *JSONReader) Exit() {
	r.levels++
}

// Once marks a field as read, or fails when it was read already.
func (r *JSONReader) Once(seen *bool) bool {
	if *seen {
		r.Fail("a repeated field")
		return false
	}
	*seen = true
	return r.err == nil
}

// Require fails when a field that isn't optional wasn't read.
func (r *JSONReader) Require(seen bool, name string) {
	if !seen {
		r.Fail("a missing field: " + name)
	}
}

// FieldsStart reads the start of the array of a struct's fields when an array is next, and gets
// whether it was.
func (r *JSONReader) FieldsStart() bool {
	return r.peek() == '[' && r.ArrayStart()
}

// Field reads the comma before the field at the index of the array of a struct's fields of the
// count, and fails when the array ends before it.
func (r *JSONReader) Field(index, count int) bool {
	if !r.Next() {
		r.Len(index, count)
		return false
	}
	return true
}

// FieldsEnd reads the end of the array of a struct's fields, and fails when it has more than the
// count.
func (r *JSONReader) FieldsEnd(count int) {
	if r.Next() {
		r.Fail("more than " + strconv.Itoa(count) + " elements")
	}
}

// space skips whitespace.
func (r *JSONReader) space() {
	for r.pos < len(r.data) {
		switch r.data[r.pos] {
		case ' ', '\t', '\n', '\r':
			r.pos++
		default:
			return
		}
	}
}

// peek gets the next byte after whitespace, or 0 at the end or after an error.
func (r *JSONReader) peek() byte {
	if r.err != nil {
		return 0
	}
	r.space()
	if r.pos == len(r.data) {
		return 0
	}
	return r.data[r.pos]
}

// literal reads the literal word.
func (r *JSONReader) literal(word string) bool {
	if len(r.data)-r.pos < len(word) || string(r.data[r.pos:r.pos+len(word)]) != word {
		r.Fail("expected " + word)
		return false
	}
	r.pos += len(word)
	return true
}

// Null reads null when it is next, and gets whether it was.
func (r *JSONReader) Null() bool {
	if r.peek() != 'n' {
		return false
	}
	return r.literal("null")
}

// Bool reads a bool.
func (r *JSONReader) Bool() bool {
	switch r.peek() {
	case 't':
		return r.literal("true")
	case 'f':
		r.literal("false")
		return false
	default:
		r.Fail("expected a bool")
		return false
	}
}

// ObjectStart reads the start of an object.
func (r *JSONReader) ObjectStart() bool {
	if r.peek() != '{' {
		r.Fail("expected an object")
		return false
	}
	r.pos++
	r.first = true
	return true
}

// More gets whether the object has another entry, and reads the comma or the end of the object.
func (r *JSONReader) More() bool {
	return r.more('}')
}

// ArrayStart reads the start of an array.
func (r *JSONReader) ArrayStart() bool {
	if r.peek() != '[' {
		r.Fail("expected an array")
		return false
	}
	r.pos++
	r.first = true
	return true
}

// Next gets whether the array has another element, and reads the comma or the end of the array.
func (r *JSONReader) Next() bool {
	return r.more(']')
}

// more gets whether there is another value before the end, after a comma unless it is the first.
func (r *JSONReader) more(end byte) bool {
	c := r.peek()
	if c == end {
		r.pos++
		r.first = false
		return false
	}
	if r.err != nil {
		return false
	}
	if r.first {
		r.first = false
		return true
	}
	if c != ',' {
		r.Fail("expected a comma or the end")
		return false
	}
	r.pos++
	return true
}

// Key reads the key of an entry of an object and its colon.
func (r *JSONReader) Key() []byte {
	key, ok := r.text()
	if !ok {
		return nil
	}
	if r.peek() != ':' {
		r.Fail("expected a colon")
		return nil
	}
	r.pos++
	return key
}

// text reads a string, which is a slice of the text or of the scratch buffer.
func (r *JSONReader) text() ([]byte, bool) {
	if r.peek() != '"' {
		r.Fail("expected a string")
		return nil, false
	}
	r.pos++
	start := r.pos
	for r.pos < len(r.data) {
		c := r.data[r.pos]
		switch {
		case c == '"':
			text := r.data[start:r.pos]
			r.pos++
			if !utf8.Valid(text) {
				r.Fail("invalid UTF-8")
				return nil, false
			}
			return text, true
		case c == '\\':
			return r.escapedText(start)
		case c < 0x20:
			r.Fail("a control character in a string")
			return nil, false
		default:
			r.pos++
		}
	}
	r.Fail("an unterminated string")
	return nil, false
}

// escapedText reads the rest of a string with escapes, from its start, into the scratch buffer.
func (r *JSONReader) escapedText(start int) ([]byte, bool) {
	r.scratch = append(r.scratch[:0], r.data[start:r.pos]...)
	for r.pos < len(r.data) {
		c := r.data[r.pos]
		switch {
		case c == '"':
			r.pos++
			if !utf8.Valid(r.scratch) {
				r.Fail("invalid UTF-8")
				return nil, false
			}
			return r.scratch, true
		case c < 0x20:
			r.Fail("a control character in a string")
			return nil, false
		case c != '\\':
			r.scratch = append(r.scratch, c)
			r.pos++
			continue
		}
		if r.pos+1 == len(r.data) {
			break
		}
		escape := r.data[r.pos+1]
		r.pos += 2
		switch escape {
		case '"', '\\', '/':
			r.scratch = append(r.scratch, escape)
		case 'b':
			r.scratch = append(r.scratch, '\b')
		case 'f':
			r.scratch = append(r.scratch, '\f')
		case 'n':
			r.scratch = append(r.scratch, '\n')
		case 'r':
			r.scratch = append(r.scratch, '\r')
		case 't':
			r.scratch = append(r.scratch, '\t')
		case 'u':
			v, ok := r.hex4()
			if !ok {
				return nil, false
			}
			if utf16.IsSurrogate(rune(v)) {
				if v >= 0xDC00 || r.pos+1 >= len(r.data) || r.data[r.pos] != '\\' ||
					r.data[r.pos+1] != 'u' {
					r.Fail("a lone surrogate")
					return nil, false
				}
				r.pos += 2
				low, ok := r.hex4()
				if !ok {
					return nil, false
				}
				if low < 0xDC00 || low > 0xDFFF {
					r.Fail("a lone surrogate")
					return nil, false
				}
				v = rune(utf16.DecodeRune(rune(v), rune(low)))
			}
			r.scratch = utf8.AppendRune(r.scratch, rune(v))
		default:
			r.Fail("an invalid escape")
			return nil, false
		}
	}
	r.Fail("an unterminated string")
	return nil, false
}

// hex4 reads the 4 hex digits of a \u escape.
func (r *JSONReader) hex4() (rune, bool) {
	if len(r.data)-r.pos < 4 {
		r.Fail("an invalid escape")
		return 0, false
	}
	v := rune(0)
	for _, c := range r.data[r.pos : r.pos+4] {
		digit := fromHex(c)
		if digit > 15 {
			r.Fail("an invalid escape")
			return 0, false
		}
		v = v<<4 | rune(digit)
	}
	r.pos += 4
	return v, true
}

// number reads a number, and gets its text and whether it is an integer.
func (r *JSONReader) number() ([]byte, bool, bool) {
	c := r.peek()
	if c != '-' && (c < '0' || c > '9') {
		r.Fail("expected a number")
		return nil, false, false
	}
	start := r.pos
	if c == '-' {
		r.pos++
	}
	if !r.digits() {
		return nil, false, false
	}
	if r.leadingZero(start) {
		r.Fail("a number with a leading zero")
		return nil, false, false
	}
	integer := true
	if r.pos < len(r.data) && r.data[r.pos] == '.' {
		integer = false
		r.pos++
		if !r.digits() {
			return nil, false, false
		}
	}
	if r.pos < len(r.data) && (r.data[r.pos] == 'e' || r.data[r.pos] == 'E') {
		integer = false
		r.pos++
		if r.pos < len(r.data) && (r.data[r.pos] == '+' || r.data[r.pos] == '-') {
			r.pos++
		}
		if !r.digits() {
			return nil, false, false
		}
	}
	return r.data[start:r.pos], integer, true
}

// leadingZero checks if the integer part of the number from the start has a leading zero.
func (r *JSONReader) leadingZero(start int) bool {
	if r.data[start] == '-' {
		start++
	}
	return r.data[start] == '0' && r.pos-start > 1
}

// digits reads one or more digits.
func (r *JSONReader) digits() bool {
	start := r.pos
	for r.pos < len(r.data) && r.data[r.pos] >= '0' && r.data[r.pos] <= '9' {
		r.pos++
	}
	if r.pos == start {
		r.Fail("expected a digit")
		return false
	}
	return true
}

// integer reads an integer number, as a u64 and whether it is negative.
func (r *JSONReader) integer() (uint64, bool, bool) {
	text, integer, ok := r.number()
	if !ok {
		return 0, false, false
	}
	if !integer {
		r.Fail("expected an integer")
		return 0, false, false
	}
	negative := text[0] == '-'
	if negative {
		text = text[1:]
	}
	v, err := strconv.ParseUint(string(text), 10, 64)
	if err != nil {
		r.Fail("an integer out of range")
		return 0, false, false
	}
	if negative && v == 0 {
		r.Fail("expected an integer, not -0")
		return 0, false, false
	}
	return v, negative, true
}

// Uint reads an unsigned integer number of the bits.
func (r *JSONReader) Uint(bits int) uint64 {
	v, negative, ok := r.integer()
	if !ok {
		return 0
	}
	if negative || bits < 64 && v >= 1<<bits {
		r.Fail("an integer out of range")
		return 0
	}
	return v
}

// Int reads a signed integer number of the bits.
func (r *JSONReader) Int(bits int) int64 {
	v, negative, ok := r.integer()
	if !ok {
		return 0
	}
	limit := uint64(1) << (bits - 1)
	if negative && v > limit || !negative && v >= limit {
		r.Fail("an integer out of range")
		return 0
	}
	if negative {
		return int64(-v)
	}
	return int64(v)
}

// Uint64 reads a u64, as text or as a number.
func (r *JSONReader) Uint64() uint64 {
	if r.peek() != '"' {
		return r.Uint(64)
	}
	text, ok := r.text()
	if !ok {
		return 0
	}
	v, ok := ParseUint64Text(text)
	if !ok {
		r.Fail("an invalid u64")
	}
	return v
}

// Int64 reads an i64, as text or as a number.
func (r *JSONReader) Int64() int64 {
	if r.peek() != '"' {
		return r.Int(64)
	}
	text, ok := r.text()
	if !ok {
		return 0
	}
	v, ok := ParseInt64Text(text)
	if !ok {
		r.Fail("an invalid i64")
	}
	return v
}

// Uint128 reads a u128, as text or as a number.
func (r *JSONReader) Uint128() Uint128 {
	if r.peek() != '"' {
		return Uint128From(r.Uint(64))
	}
	text, ok := r.text()
	if !ok {
		return Uint128{}
	}
	v, ok := ParseUint128(string(text))
	if !ok {
		r.Fail("an invalid u128")
	}
	return v
}

// Int128 reads an i128, as text or as a number.
func (r *JSONReader) Int128() Int128 {
	text, ok := r.textOrInteger()
	if !ok {
		return Int128{}
	}
	v, ok := ParseInt128(text)
	if !ok {
		r.Fail("an invalid i128")
	}
	return v
}

// Float32 reads an f32, as a number or as the text of a NaN or an infinity.
//
// A number is read as an f64 and rounded to an f32, and a finite number too large for an f32 fails.
func (r *JSONReader) Float32() float32 {
	if r.peek() == '"' {
		return float32(r.floatText())
	}
	text, integer, ok := r.number()
	if !ok {
		return 0
	}
	if integer {
		if v, err := strconv.ParseUint(string(text), 10, 64); err == nil {
			return float32(v)
		}
		if v, err := strconv.ParseInt(string(text), 10, 64); err == nil {
			return float32(v)
		}
	}
	v := r.parseFloat(text)
	if math.IsInf(float64(float32(v)), 0) {
		r.Fail("a number out of range")
		return 0
	}
	return float32(v)
}

// Float64 reads an f64, as a number or as the text of a NaN or an infinity.
func (r *JSONReader) Float64() float64 {
	if r.peek() == '"' {
		return r.floatText()
	}
	text, integer, ok := r.number()
	if !ok {
		return 0
	}
	if integer {
		if v, err := strconv.ParseUint(string(text), 10, 64); err == nil {
			return float64(v)
		}
		if v, err := strconv.ParseInt(string(text), 10, 64); err == nil {
			return float64(v)
		}
	}
	return r.parseFloat(text)
}

// Float16 reads an f16, as a number or as the text of a NaN or an infinity.
//
// A number is read as an f64 and rounded to an f16, and a finite number too large for an f16 fails.
func (r *JSONReader) Float16() Float16 {
	if r.peek() == '"' {
		return Float16From(r.floatText())
	}
	v := Float16From(r.Float64())
	if !v.IsFinite() && r.err == nil {
		r.Fail("a number out of range")
		return Float16{}
	}
	return v
}

// Float128 reads an f128, from the text of a number, a NaN or an infinity.
//
// A number isn't read, since it would be rounded.
func (r *JSONReader) Float128() Float128 {
	text, ok := r.text()
	if !ok {
		return Float128{}
	}
	v, ok := ParseFloat128(string(text))
	if !ok {
		r.Fail("an invalid f128")
	}
	return v
}

// Probability reads the number of a probability, from 0 to 1.
func (r *JSONReader) Probability() float64 {
	if r.peek() == '"' {
		r.Fail("expected a number")
		return 0
	}
	v := r.Float64()
	if !(v >= 0 && v <= 1) {
		r.Fail("a probability out of range")
		return 0
	}
	return v
}

// BigInt reads a bigint, as decimal text or as an integer number.
func (r *JSONReader) BigInt() BigInt {
	text, ok := r.textOrInteger()
	if !ok {
		return new(big.Int)
	}
	v, ok := parseJSONBigInt(text)
	if !ok {
		r.Fail("an invalid bigint")
		return new(big.Int)
	}
	return v
}

// textOrInteger reads text, or the text of an integer number that an i64 or a u64 holds.
func (r *JSONReader) textOrInteger() (string, bool) {
	if r.peek() == '"' {
		text, ok := r.text()
		return string(text), ok
	}
	v, negative, ok := r.integer()
	switch {
	case !ok:
		return "", false
	case negative && v > 1<<63:
		r.Fail("an integer out of range")
		return "", false
	case negative:
		return "-" + strconv.FormatUint(v, 10), true
	default:
		return strconv.FormatUint(v, 10), true
	}
}

// DecodeFixed64JSON reads a fixed<P, S> of at most 18 digits into the target.
//
// It is the text of a decimal with at most S digits after the point, or an integer number.
func DecodeFixed64JSON[P, S Digits](r *JSONReader, target *Fixed64[P, S]) {
	if text, ok := r.textOrInteger(); ok {
		if *target, ok = ParseFixed64[P, S](text); !ok {
			r.Fail("an invalid decimal")
		}
	}
}

// DecodeFixed128JSON reads a fixed<P, S> of more than 18 digits into the target.
//
// It is the text of a decimal with at most S digits after the point, or an integer number.
func DecodeFixed128JSON[P, S Digits](r *JSONReader, target *Fixed128[P, S]) {
	if text, ok := r.textOrInteger(); ok {
		if *target, ok = ParseFixed128[P, S](text); !ok {
			r.Fail("an invalid decimal")
		}
	}
}

// parseFloat parses the text of a number as an f64, and fails when it is too large.
func (r *JSONReader) parseFloat(text []byte) float64 {
	v, err := strconv.ParseFloat(string(text), 64)
	if err != nil && math.IsInf(v, 0) {
		r.Fail("a number out of range")
		return 0
	}
	return v
}

// floatText reads the text of a NaN or an infinity.
func (r *JSONReader) floatText() float64 {
	text, ok := r.text()
	if !ok {
		return 0
	}
	switch string(text) {
	case "NaN":
		return math.NaN()
	case "Infinity":
		return math.Inf(1)
	case "-Infinity":
		return math.Inf(-1)
	default:
		r.Fail("expected a number, NaN, Infinity or -Infinity")
		return 0
	}
}

// Char reads a char, as text of one char.
func (r *JSONReader) Char() rune {
	text, ok := r.text()
	if !ok {
		return 0
	}
	v, ok := ParseCharText(text)
	if !ok {
		r.Fail("expected one char")
	}
	return v
}

// String reads a string.
func (r *JSONReader) String() string {
	text, ok := r.text()
	if !ok {
		return ""
	}
	return string(text)
}

// UUID reads a uuid.
func (r *JSONReader) UUID() UUID {
	text, ok := r.text()
	if !ok {
		return UUID{}
	}
	v, ok := ParseUUID(string(text))
	if !ok {
		r.Fail("an invalid uuid")
	}
	return v
}

// Bytes reads bytes from padded base-64 text, and gets nil for none.
func (r *JSONReader) Bytes() []byte {
	text, ok := r.text()
	if !ok {
		return nil
	}
	v, ok := decodeBase64(nil, text)
	if !ok {
		r.Fail("invalid base-64")
	}
	return v
}

// ByteArray reads the bytes of the target from padded base-64 text of exactly as many bytes.
func (r *JSONReader) ByteArray(target []byte) {
	text, ok := r.text()
	if !ok {
		return
	}
	decodedLen, ok := base64DecodedLen(text)
	if !ok {
		r.Fail("invalid base-64")
		return
	}
	if decodedLen != len(target) {
		r.Fail("base-64 of " + strconv.Itoa(decodedLen) + " bytes, not " + strconv.Itoa(len(target)))
		return
	}
	v, ok := decodeBase64(target[:0], text)
	if !ok {
		r.Fail("invalid base-64")
		return
	}
	_ = v
}

// Bools reads an array of bools, and gets nil for none.
func (r *JSONReader) Bools() []bool {
	var v []bool
	if r.ArrayStart() {
		for r.Next() {
			v = append(v, r.Bool())
		}
	}
	return v
}

// BoolArray reads an array of exactly as many bools as the target has.
func (r *JSONReader) BoolArray(target []bool) {
	i := 0
	if r.ArrayStart() {
		for r.Next() {
			if i == len(target) {
				r.Fail("too many elements")
				return
			}
			target[i] = r.Bool()
			i++
		}
	}
	r.Len(i, len(target))
}

// Len fails when an array has a length other than the length of its type.
func (r *JSONReader) Len(actual, expected int) {
	if actual != expected {
		r.Fail(strconv.Itoa(actual) + " elements, not " + strconv.Itoa(expected))
	}
}

// Bitset reads a bitset from an array of bools.
func (r *JSONReader) Bitset() Bitset {
	return NewBitset(r.Bools()...)
}

// Date reads a date from its ISO 8601 text.
func (r *JSONReader) Date() Date {
	text, ok := r.text()
	if !ok {
		return 0
	}
	v, ok := parseDate(string(text))
	if !ok {
		r.Fail("an invalid date")
	}
	return v
}

// TimeOfDay reads a time of day from its ISO 8601 text.
func (r *JSONReader) TimeOfDay() TimeOfDay {
	text, ok := r.text()
	if !ok {
		return 0
	}
	v, ok := parseTimeOfDay(string(text))
	if !ok {
		r.Fail("an invalid time of day")
	}
	return v
}

// Enum reads an enum as the text of a name, or as a tag number. A name may be a tag as text.
func (r *JSONReader) Enum() (name []byte, tag uint16) {
	if r.peek() == '"' {
		text, _ := r.text()
		return text, 0
	}
	v := r.Uint(16)
	if v == 0 && r.err == nil {
		r.FailWith(ErrInvalidEnum)
	}
	return nil, uint16(v)
}

// EnumName fails for the name of an enum case that isn't a case of the enum.
func (r *JSONReader) EnumName(name []byte) {
	r.Fail("an unknown case: " + strconv.Quote(string(name)))
}

// Variant reads the start of a variant: an object of one entry, or the name of an empty case.
//
// It gets the name of the case, and whether a value follows. A value is ended by VariantEnd.
func (r *JSONReader) Variant() (name []byte, value bool) {
	if r.peek() == '"' {
		text, _ := r.text()
		return text, false
	}
	if !r.ObjectStart() || !r.More() {
		r.Fail("expected one case")
		return nil, false
	}
	return r.Key(), true
}

// VariantEnd reads the end of the object of a variant that had a value.
func (r *JSONReader) VariantEnd() {
	if r.More() {
		r.Fail("expected one case")
	}
}

// EmptyCase reads the value of an empty case, which can only be null.
func (r *JSONReader) EmptyCase(value bool) {
	if value && !r.Null() {
		r.Fail("expected null")
	}
}

// CaseValue fails when a case that has a value is only a name.
func (r *JSONReader) CaseValue(value bool) bool {
	if !value {
		r.Fail("a case without its value")
	}
	return value && r.err == nil
}

// UnknownField reads an unknown field of a message, as base-64 bytes, into the fields.
func (r *JSONReader) UnknownField(fields *UnknownFields, tag uint16) {
	text, ok := r.text()
	if !ok {
		return
	}
	value, ok := decodeBase64([]byte{}, text)
	if !ok {
		r.Fail("invalid base-64")
		return
	}
	*fields = append(*fields, UnknownField{Tag: tag, Value: value})
}

// TaggedField reads the bytes of the field with the tag, as a message with no other field.
func (r *JSONReader) TaggedField(tag uint16) MessageReader {
	m := MessageReader{b: r.Bytes(), tag: noTag}
	if r.err == nil {
		m.tag = uint32(tag)
	}
	return m
}

// FinishUnknownFields sorts the unknown fields by tag and fails if any tag is repeated.
func (r *JSONReader) FinishUnknownFields(fields UnknownFields) {
	if len(fields) < 2 {
		return
	}
	ordered := true
	for i := 1; i < len(fields); i++ {
		if fields[i-1].Tag >= fields[i].Tag {
			ordered = false
			break
		}
	}
	if ordered {
		return
	}
	slices.SortFunc(fields, func(a, b UnknownField) int {
		return compareOrdered(a.Tag, b.Tag)
	})
	for i := 1; i < len(fields); i++ {
		if fields[i-1].Tag == fields[i].Tag {
			r.Fail("a repeated field")
			return
		}
	}
}

// Skip reads any value, which is ignored.
func (r *JSONReader) Skip() {
	r.skip(0)
}

// skip reads any value in the depth of arrays and objects.
func (r *JSONReader) skip(depth int) {
	if depth == maxSkipDepth {
		r.Fail("too deep")
		return
	}
	switch c := r.peek(); {
	case c == '{':
		r.ObjectStart()
		for r.More() {
			r.Key()
			r.skip(depth + 1)
		}
	case c == '[':
		r.ArrayStart()
		for r.Next() {
			r.skip(depth + 1)
		}
	case c == '"':
		r.text()
	case c == 't' || c == 'f':
		r.Bool()
	case c == 'n':
		r.literal("null")
	default:
		r.number()
	}
}

// IsDigits checks if the text is ASCII digits, as the key of a field by its tag would be.
func IsDigits(text []byte) bool {
	for _, c := range text {
		if c < '0' || c > '9' {
			return false
		}
	}
	return len(text) > 0
}

// ParseUint64Text parses a u64 as decimal digits with leading zeros allowed and no sign.
func ParseUint64Text(text []byte) (uint64, bool) {
	if len(text) == 0 || text[0] < '0' || text[0] > '9' {
		return 0, false
	}
	v, err := strconv.ParseUint(string(text), 10, 64)
	return v, err == nil
}

// ParseInt64Text parses an i64 as decimal digits with an optional '-' sign and leading zeros allowed.
func ParseInt64Text(text []byte) (int64, bool) {
	body := text
	if len(body) > 0 && body[0] == '-' {
		body = body[1:]
	}
	if len(body) == 0 || body[0] < '0' || body[0] > '9' {
		return 0, false
	}
	v, err := strconv.ParseInt(string(text), 10, 64)
	return v, err == nil
}

// ParseCharText parses text of exactly one char.
func ParseCharText(text []byte) (rune, bool) {
	v, size := utf8.DecodeRune(text)
	return v, size > 0 && size == len(text) && v != utf8.RuneError || string(text) == "�"
}

// NotRepeated fails when a field that is read is present already, and gets whether to read it.
func (r *JSONReader) NotRepeated(present bool) bool {
	if present {
		r.Fail("a repeated field")
	}
	return r.err == nil
}

// Below fails when the index of an element of an array isn't below its length.
//
// It gets whether the index is below the length.
func (r *JSONReader) Below(index, length int) bool {
	if index >= length {
		r.Fail("more than " + strconv.Itoa(length) + " elements")
		return false
	}
	return true
}

// EnumTag gets the tag number of a case of an enum that was read by Enum.
//
// The case is the tag, or a name that is the text of a tag number. It fails for any other name.
func (r *JSONReader) EnumTag(name []byte, tag uint16) uint16 {
	if name == nil {
		return tag
	}
	if v, ok := ParseTag(name); ok {
		return v
	}
	r.EnumName(name)
	return 0
}

// UnknownCase fails for the name of a case that isn't a case of the variant.
func (r *JSONReader) UnknownCase(name []byte) {
	r.Fail("an unknown case: " + strconv.Quote(string(name)))
}

// PairKey reads the start of an entry of a map whose keys aren't text, and gets if the key follows.
//
// An entry is an array of its key and its value.
func (r *JSONReader) PairKey() bool {
	if !r.ArrayStart() || !r.Next() {
		r.Fail("expected a key & a value")
		return false
	}
	return true
}

// PairValue reads the comma between the key and the value of an entry.
func (r *JSONReader) PairValue() {
	if !r.Next() {
		r.Fail("expected a key & a value")
	}
}

// PairEnd reads the end of an entry.
func (r *JSONReader) PairEnd() {
	if r.Next() {
		r.Fail("expected a key & a value")
	}
}

// keyInteger reads a key of an object as an integer number in text, like serde_json reads it.
func (r *JSONReader) keyInteger() (uint64, bool, bool) {
	key := r.Key()
	if r.err != nil {
		return 0, false, false
	}
	negative := len(key) > 0 && key[0] == '-'
	digits := key
	if negative {
		digits = key[1:]
	}
	if !IsDigits(digits) || len(digits) > 1 && digits[0] == '0' {
		r.Fail("expected an integer key")
		return 0, false, false
	}
	v, err := strconv.ParseUint(string(digits), 10, 64)
	if err != nil || negative && v == 0 {
		r.Fail("an integer key out of range")
		return 0, false, false
	}
	return v, negative, true
}

// KeyUint reads a key of an object as an unsigned integer of the bits, up to 32.
func (r *JSONReader) KeyUint(bits int) uint64 {
	v, negative, ok := r.keyInteger()
	if ok && (negative || v >= 1<<bits) {
		r.Fail("an integer key out of range")
		return 0
	}
	return v
}

// KeyInt reads a key of an object as a signed integer of the bits, up to 32.
func (r *JSONReader) KeyInt(bits int) int64 {
	v, negative, ok := r.keyInteger()
	limit := uint64(1) << (bits - 1)
	if !ok || negative && v > limit || !negative && v >= limit {
		if ok {
			r.Fail("an integer key out of range")
		}
		return 0
	}
	if negative {
		return -int64(v)
	}
	return int64(v)
}

// keyText reads a key of an object, and parses it with the parse fn, which fails with the reason.
func keyText[T any](r *JSONReader, parse func(text string) (T, bool), reason string) T {
	key := r.Key()
	var zero T
	if r.err != nil {
		return zero
	}
	v, ok := parse(string(key))
	if !ok {
		r.Fail(reason)
		return zero
	}
	return v
}

// KeyUint64 reads a key of an object as a u64, like Rust parses it.
func (r *JSONReader) KeyUint64() uint64 {
	return keyText(r, func(text string) (uint64, bool) {
		return ParseUint64Text([]byte(text))
	}, "an invalid u64 key")
}

// KeyInt64 reads a key of an object as an i64, like Rust parses it.
func (r *JSONReader) KeyInt64() int64 {
	return keyText(r, func(text string) (int64, bool) {
		return ParseInt64Text([]byte(text))
	}, "an invalid i64 key")
}

// KeyUint128 reads a key of an object as a u128, like Rust parses it.
func (r *JSONReader) KeyUint128() Uint128 {
	return keyText(r, ParseUint128, "an invalid u128 key")
}

// KeyInt128 reads a key of an object as an i128, like Rust parses it.
func (r *JSONReader) KeyInt128() Int128 {
	return keyText(r, ParseInt128, "an invalid i128 key")
}

// KeyBigInt reads a key of an object as a bigint.
func (r *JSONReader) KeyBigInt() BigInt {
	if v := keyText(r, parseJSONBigInt, "an invalid bigint key"); v != nil {
		return v
	}
	return new(big.Int)
}

// KeyFixed64 reads a key of an object as a fixed<P, S> of at most 18 digits.
func KeyFixed64[P, S Digits](r *JSONReader) Fixed64[P, S] {
	return keyText(r, ParseFixed64[P, S], "an invalid decimal key")
}

// KeyFixed128 reads a key of an object as a fixed<P, S> of more than 18 digits.
func KeyFixed128[P, S Digits](r *JSONReader) Fixed128[P, S] {
	return keyText(r, ParseFixed128[P, S], "an invalid decimal key")
}

// KeyChar reads a key of an object as a char.
func (r *JSONReader) KeyChar() rune {
	return keyText(r, func(text string) (rune, bool) {
		return ParseCharText([]byte(text))
	}, "expected one char")
}

// KeyString reads a key of an object.
func (r *JSONReader) KeyString() string {
	return string(r.Key())
}

// KeyUUID reads a key of an object as a uuid.
func (r *JSONReader) KeyUUID() UUID {
	return keyText(r, ParseUUID, "an invalid uuid key")
}

// KeyDate reads a key of an object as a date.
func (r *JSONReader) KeyDate() Date {
	return keyText(r, parseDate, "an invalid date key")
}

// KeyTimeOfDay reads a key of an object as a time of day.
func (r *JSONReader) KeyTimeOfDay() TimeOfDay {
	return keyText(r, parseTimeOfDay, "an invalid time of day key")
}

// KeyEnum reads a key of an object as a case of an enum, with the parse fn of the enum.
func KeyEnum[T ~uint16](r *JSONReader, parse func(text string) (T, bool)) T {
	key := r.Key()
	if r.err != nil {
		return 0
	}
	v, ok := parse(string(key))
	if !ok {
		r.EnumName(key)
	}
	return v
}
