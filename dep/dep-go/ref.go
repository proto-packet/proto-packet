package protopacket

import (
	"encoding/binary"
	"math"
)

// The readers of the bytes of values that were checked, which the generated refs use.
//
// A reader of a value with a check of its own, like a bool, reads it without the check again.

// ReadBool reads a bool byte.
func ReadBool(b []byte) bool {
	return b[0] == 1
}

// ReadUint8 reads a u8.
func ReadUint8(b []byte) uint8 {
	return b[0]
}

// ReadInt8 reads an i8.
func ReadInt8(b []byte) int8 {
	return int8(b[0])
}

// ReadFloat32 reads an f32.
func ReadFloat32(b []byte) float32 {
	return math.Float32frombits(binary.LittleEndian.Uint32(b))
}

// ReadFloat64 reads an f64.
func ReadFloat64(b []byte) float64 {
	return math.Float64frombits(binary.LittleEndian.Uint64(b))
}

// ReadFloat16 reads an f16.
func ReadFloat16(b []byte) Float16 {
	return Float16{bits: binary.LittleEndian.Uint16(b)}
}

// ReadFloat128 reads an f128.
func ReadFloat128(b []byte) Float128 {
	return Float128{bits: DecodeUint128(b)}
}

// ReadFixed64 reads a fixed<P, S> of at most 18 digits.
func ReadFixed64[P, S Digits](b []byte) Fixed64[P, S] {
	return Fixed64[P, S]{scaled: DecodeInt64(b)}
}

// ReadFixed128 reads a fixed<P, S> of more than 18 digits.
func ReadFixed128[P, S Digits](b []byte) Fixed128[P, S] {
	return Fixed128[P, S]{scaled: DecodeInt128(b)}
}

// ReadProbability8 reads a p8.
func ReadProbability8(b []byte) Probability8 {
	return Probability8(b[0])
}

// ReadProbability16 reads a p16.
func ReadProbability16(b []byte) Probability16 {
	return Probability16(DecodeUint16(b))
}

// ReadProbability32 reads a p32.
func ReadProbability32(b []byte) Probability32 {
	return Probability32(DecodeUint32(b))
}

// ReadBigInt reads a bigint.
func ReadBigInt(b []byte) BigInt {
	return bigIntOf(b)
}

// ReadChar reads a char.
func ReadChar(b []byte) rune {
	return rune(binary.LittleEndian.Uint32(b))
}

// ReadString reads a string, as a copy of its bytes.
func ReadString(b []byte) string {
	return string(b)
}

// ReadBytes gets the bytes without a copy, with no room to append over the bytes after them.
func ReadBytes(b []byte) []byte {
	return b[:len(b):len(b)]
}

// ReadBitset reads a bitset, as a copy of its bytes.
func ReadBitset(b []byte) Bitset {
	return Bitset{encoded: string(b)}
}

// ReadDate reads a date.
func ReadDate(b []byte) Date {
	return Date(DecodeInt32(b))
}

// ReadNanotime reads a nanotime.
func ReadNanotime(b []byte) Nanotime {
	return Nanotime(DecodeInt64(b))
}

// ReadMicrotime reads a microtime.
func ReadMicrotime(b []byte) Microtime {
	return Microtime(DecodeInt64(b))
}

// ReadMillitime reads a millitime.
func ReadMillitime(b []byte) Millitime {
	return Millitime(DecodeInt64(b))
}

// ReadDuration reads a duration.
func ReadDuration(b []byte) Duration {
	return Duration(DecodeInt64(b))
}

// ReadTimeOfDay reads a time of day.
func ReadTimeOfDay(b []byte) TimeOfDay {
	return TimeOfDay(DecodeUint64(b))
}

// ReadEnum reads an enum.
func ReadEnum[E ~uint16](b []byte) E {
	return E(binary.LittleEndian.Uint16(b))
}

// ReadRef gets the ref of a struct, a message or a variant, like ReadBytes gets bytes.
func ReadRef[R ~[]byte](b []byte) R {
	return R(b[:len(b):len(b)])
}

// ReadOption reads an optional value that isn't an enum or a variant, with the reader of its value.
func ReadOption[T any](b []byte, read func(b []byte) T) Option[T] {
	if b[0] == 0 {
		return None[T]()
	}
	return Some(read(b[1:]))
}

// ReadEnumOption reads an optional enum, which is absent when its tag is 0.
func ReadEnumOption[E ~uint16](b []byte) Option[E] {
	if tag := binary.LittleEndian.Uint16(b); tag != 0 {
		return Some(E(tag))
	}
	return None[E]()
}

// ReadVariantOption gets the ref of an optional variant, which is absent when it has no bytes.
func ReadVariantOption[R ~[]byte](b []byte) Option[R] {
	if len(b) == 0 {
		return None[R]()
	}
	return Some(ReadRef[R](b))
}

// ReadField reads the field with the tag of a checked message, with the reader of its value.
func ReadField[T any](b []byte, tag uint16, read func(b []byte) T) Option[T] {
	value, ok := MessageField(b, tag)
	if !ok {
		return None[T]()
	}
	return Some(read(value))
}

// Must panics with the error of the decoding of bytes that were checked, which never fails.
func Must(err error) {
	if err != nil {
		panic(err)
	}
}

// Clone gets a copy of the bytes.
func Clone(b []byte) []byte {
	return append(make([]byte, 0, len(b)), b...)
}

// Checked gets a reader from a decoder of bytes that were checked, which never fails on them.
func Checked[T any](decode func(b []byte) (T, error)) func(b []byte) T {
	return func(b []byte) T {
		v, _ := decode(b)
		return v
	}
}
