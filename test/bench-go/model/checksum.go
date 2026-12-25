package model

import (
	"math"
	"math/bits"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// Seed is the start of every checksum.
const Seed uint64 = 0xCBF2_9CE4_8422_2325

// Mix folds the value into the checksum h.
func Mix(h, value uint64) uint64 {
	return bits.RotateLeft64((h^value)*0x0000_0100_0000_01B3, 23)
}

// MixText folds the text into the checksum h, as its length, its first byte and its last byte.
//
//   - The bytes in between aren't read, so getting to a text is timed but reading all of it isn't.
func MixText(h uint64, text string) uint64 {
	h = Mix(h, uint64(len(text)))
	if text == "" {
		return h
	}
	return Mix(h, uint64(text[0])<<8|uint64(text[len(text)-1]))
}

// MixOption folds the optional value into the checksum h.
func MixOption(h uint64, value protopacket.Option[uint32]) uint64 {
	if !value.Valid {
		return Mix(h, 0)
	}
	return Mix(Mix(h, 1), uint64(value.Value))
}

// MixBool folds the value into the checksum h, as 1 or 0.
func MixBool(h uint64, value bool) uint64 {
	if value {
		return Mix(h, 1)
	}
	return Mix(h, 0)
}

// MixPoint folds the bits of the coordinates of a point into the checksum h.
func MixPoint(h uint64, x, y, z float32) uint64 {
	h = Mix(h, uint64(math.Float32bits(x)))
	h = Mix(h, uint64(math.Float32bits(y)))
	return Mix(h, uint64(math.Float32bits(z)))
}

// ReadIndex gets the index of the element that the ReadOne benchmark reads, of a list of the count.
//
//   - It's 9/10 of the way in, so a reader that goes through the elements in order passes most of them.
func ReadIndex(count int) int {
	return count * 9 / 10
}
