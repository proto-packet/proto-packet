package protopacket

import (
	"strconv"
	"unicode/utf8"
)

// JSONWriter appends compact JSON text to a buffer, in the form of the Rust runtime.
//
// The first error is kept and returned by Finish, and the writes after it are of no use.
type JSONWriter struct {
	buf    []byte
	err    error
	levels int
	comma  bool
}

// NewJSONWriter creates a writer that appends to the buffer.
func NewJSONWriter(buf []byte) JSONWriter {
	return JSONWriter{buf: buf, levels: MaxLevels}
}

// Finish gets the buffer, or the original buffer and the first error.
func (w *JSONWriter) Finish(original []byte) ([]byte, error) {
	if w.err != nil {
		return original, w.err
	}
	return w.buf, nil
}

// Fail keeps the error, unless there is one already.
func (w *JSONWriter) Fail(err error) {
	if w.err == nil {
		w.err = err
	}
}

// Enter enters a level, or fails when there are none left or the writer failed.
func (w *JSONWriter) Enter() bool {
	if w.err != nil {
		return false
	}
	if w.levels == 0 {
		w.Fail(ErrNestedTooDeep)
		return false
	}
	w.levels--
	return true
}

// Exit exits the level that Enter entered.
func (w *JSONWriter) Exit() {
	w.levels++
}

// value starts a value, after a comma when it follows another.
func (w *JSONWriter) value() {
	if w.comma {
		w.buf = append(w.buf, ',')
	}
	w.comma = true
}

// ObjectStart starts an object.
func (w *JSONWriter) ObjectStart() {
	w.value()
	w.buf = append(w.buf, '{')
	w.comma = false
}

// ObjectEnd ends an object.
func (w *JSONWriter) ObjectEnd() {
	w.buf = append(w.buf, '}')
	w.comma = true
}

// ArrayStart starts an array.
func (w *JSONWriter) ArrayStart() {
	w.value()
	w.buf = append(w.buf, '[')
	w.comma = false
}

// ArrayEnd ends an array.
func (w *JSONWriter) ArrayEnd() {
	w.buf = append(w.buf, ']')
	w.comma = true
}

// Key writes the key of the next value of an object.
func (w *JSONWriter) Key(key string) {
	w.value()
	w.buf = appendJSONString(w.buf, key)
	w.buf = append(w.buf, ':')
	w.comma = false
}

// KeyUint writes an unsigned integer key.
func (w *JSONWriter) KeyUint(key uint64) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = strconv.AppendUint(w.buf, key, 10)
	w.buf = append(w.buf, '"', ':')
	w.comma = false
}

// KeyInt writes a signed integer key.
func (w *JSONWriter) KeyInt(key int64) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = strconv.AppendInt(w.buf, key, 10)
	w.buf = append(w.buf, '"', ':')
	w.comma = false
}

// KeyChar writes a char key, or fails when it isn't a Unicode scalar value.
func (w *JSONWriter) KeyChar(key rune) {
	if !utf8.ValidRune(key) {
		w.Fail(ErrInvalidChar)
		return
	}
	w.Key(string(key))
}

// KeyString writes a string key, or fails when it isn't UTF-8.
func (w *JSONWriter) KeyString(key string) {
	if !utf8.ValidString(key) {
		w.Fail(ErrInvalidUTF8)
		return
	}
	w.Key(key)
}

// KeyBigInt writes a bigint key, where nil is 0, or fails when it has too many digits.
func (w *JSONWriter) KeyBigInt(key BigInt) {
	text, ok := jsonBigIntText(key)
	if !ok {
		w.Fail(ErrTooLarge)
		return
	}
	w.Key(text)
}

// KeyTimeOfDay writes a time of day key, or fails when it is a day or more.
func (w *JSONWriter) KeyTimeOfDay(key TimeOfDay) {
	if key >= Day {
		w.Fail(ErrInvalidTimeOfDay)
		return
	}
	w.Key(key.String())
}

// Null writes null.
func (w *JSONWriter) Null() {
	w.value()
	w.buf = append(w.buf, "null"...)
}

// Bool writes a bool.
func (w *JSONWriter) Bool(v bool) {
	w.value()
	w.buf = strconv.AppendBool(w.buf, v)
}

// Uint writes an unsigned integer as a number.
func (w *JSONWriter) Uint(v uint64) {
	w.value()
	w.buf = strconv.AppendUint(w.buf, v, 10)
}

// Int writes a signed integer as a number.
func (w *JSONWriter) Int(v int64) {
	w.value()
	w.buf = strconv.AppendInt(w.buf, v, 10)
}

// UintText writes an unsigned integer as text, which parsers read without rounding.
func (w *JSONWriter) UintText(v uint64) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = strconv.AppendUint(w.buf, v, 10)
	w.buf = append(w.buf, '"')
}

// IntText writes a signed integer as text, which parsers read without rounding.
func (w *JSONWriter) IntText(v int64) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = strconv.AppendInt(w.buf, v, 10)
	w.buf = append(w.buf, '"')
}

// Uint128 writes a u128 as text.
func (w *JSONWriter) Uint128(v Uint128) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = appendUint128(w.buf, v.Hi, v.Lo)
	w.buf = append(w.buf, '"')
}

// Int128 writes an i128 as text.
func (w *JSONWriter) Int128(v Int128) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = append(w.buf, v.String()...)
	w.buf = append(w.buf, '"')
}

// Float32 writes an f32 as its shortest number, or as the text of a NaN or an infinity.
func (w *JSONWriter) Float32(v float32) {
	w.value()
	w.buf = appendFloatValue(w.buf, float64(v), 32)
}

// Float64 writes an f64 as its shortest number, or as the text of a NaN or an infinity.
func (w *JSONWriter) Float64(v float64) {
	w.value()
	w.buf = appendFloatValue(w.buf, v, 64)
}

// Float16 writes an f16 as its shortest number, or as the text of a NaN or an infinity.
func (w *JSONWriter) Float16(v Float16) {
	w.value()
	w.buf = appendFloatValue(w.buf, v.shortest(), 64)
}

// Float128 writes an f128 as the text of its shortest decimal, which a number would round.
func (w *JSONWriter) Float128(v Float128) {
	w.Text(v.String())
}

// BigInt writes a bigint as its decimal text, where nil is 0, or fails when it has too many digits.
func (w *JSONWriter) BigInt(v BigInt) {
	text, ok := jsonBigIntText(v)
	if !ok {
		w.Fail(ErrTooLarge)
		return
	}
	w.Text(text)
}

// Char writes a char as text, or fails when it isn't a Unicode scalar value.
func (w *JSONWriter) Char(v rune) {
	if !utf8.ValidRune(v) {
		w.Fail(ErrInvalidChar)
		return
	}
	w.value()
	w.buf = appendJSONString(w.buf, string(v))
}

// String writes a string, or fails when it isn't UTF-8.
func (w *JSONWriter) String(v string) {
	if !utf8.ValidString(v) {
		w.Fail(ErrInvalidUTF8)
		return
	}
	w.value()
	w.buf = appendJSONString(w.buf, v)
}

// Text writes text that needs no escapes, such as the name of a case.
func (w *JSONWriter) Text(v string) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = append(w.buf, v...)
	w.buf = append(w.buf, '"')
}

// UUID writes a uuid as hyphenated lowercase text.
func (w *JSONWriter) UUID(v UUID) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = appendUUID(w.buf, v)
	w.buf = append(w.buf, '"')
}

// Bytes writes bytes as padded base-64 text.
func (w *JSONWriter) Bytes(v []byte) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = appendBase64(w.buf, v)
	w.buf = append(w.buf, '"')
}

// Bitset writes a bitset as an array of bools.
func (w *JSONWriter) Bitset(v Bitset) {
	w.Bools(v.Bits())
}

// Bools writes bools as an array.
func (w *JSONWriter) Bools(v []bool) {
	w.ArrayStart()
	for _, bit := range v {
		w.Bool(bit)
	}
	w.ArrayEnd()
}

// Date writes a date as its ISO 8601 text.
func (w *JSONWriter) Date(v Date) {
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = appendDate(w.buf, v)
	w.buf = append(w.buf, '"')
}

// TimeOfDay writes a time of day as its ISO 8601 text, or fails when it is a day or more.
func (w *JSONWriter) TimeOfDay(v TimeOfDay) {
	if v >= Day {
		w.Fail(ErrInvalidTimeOfDay)
		return
	}
	w.value()
	w.buf = append(w.buf, '"')
	w.buf = appendTimeOfDay(w.buf, v)
	w.buf = append(w.buf, '"')
}

// Enum writes the tag number of a case of an enum that the schema doesn't have, or fails for 0.
func (w *JSONWriter) Enum(tag uint16) {
	if tag == 0 {
		w.Fail(ErrInvalidEnum)
		return
	}
	w.Uint(uint64(tag))
}

// Unrecognized writes a case of a variant that the schema doesn't have, as base-64 by its tag.
func (w *JSONWriter) Unrecognized(tag uint16, value []byte) {
	if tag == 0 {
		w.Fail(ErrInvalidVariant)
		return
	}
	if !w.Enter() {
		return
	}
	w.ObjectStart()
	w.KeyUint(uint64(tag))
	w.Bytes(value)
	w.ObjectEnd()
	w.Exit()
}

// Variant writes a variant, or fails when it has no case.
func (w *JSONWriter) Variant(v Variant) {
	if v == nil {
		w.Fail(ErrInvalidVariant)
		return
	}
	v.EncodeJSON(w)
}

// UnknownFields writes the unknown fields of a message, as their tags and their base-64 bytes.
func (w *JSONWriter) UnknownFields(fields UnknownFields) {
	for _, field := range fields {
		w.KeyUint(uint64(field.Tag))
		w.Bytes(field.Value)
	}
}

// appendJSONString appends the JSON text of a UTF-8 string, with the escapes of serde_json.
func appendJSONString(buf []byte, s string) []byte {
	const hex = "0123456789abcdef"
	buf = append(buf, '"')
	start := 0
	for i := 0; i < len(s); i++ {
		c := s[i]
		if c >= 0x20 && c != '"' && c != '\\' {
			continue
		}
		buf = append(buf, s[start:i]...)
		switch c {
		case '"':
			buf = append(buf, '\\', '"')
		case '\\':
			buf = append(buf, '\\', '\\')
		case '\b':
			buf = append(buf, '\\', 'b')
		case '\f':
			buf = append(buf, '\\', 'f')
		case '\n':
			buf = append(buf, '\\', 'n')
		case '\r':
			buf = append(buf, '\\', 'r')
		case '\t':
			buf = append(buf, '\\', 't')
		default:
			buf = append(buf, '\\', 'u', '0', '0', hex[c>>4], hex[c&15])
		}
		start = i + 1
	}
	buf = append(buf, s[start:]...)
	return append(buf, '"')
}
