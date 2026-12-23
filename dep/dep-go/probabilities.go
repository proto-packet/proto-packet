package protopacket

import (
	"math"
	"strconv"
)

// Probability8 is a p8, the probability `n / 255` of its bits n, so 0 and 1 are exact.
type Probability8 uint8

// Probability8Of gets the probability nearest to the value, clamped to 0 and 1, where NaN is 0.
func Probability8Of(v float64) Probability8 {
	return Probability8(probabilityBits(v, math.MaxUint8))
}

// Float64 gets the probability as the f64 nearest to it, which Probability8Of reads back as it.
func (p Probability8) Float64() float64 {
	return float64(p) / math.MaxUint8
}

// String gets the text of the f64 of the probability.
func (p Probability8) String() string {
	return strconv.FormatFloat(p.Float64(), 'g', -1, 64)
}

// Probability16 is a p16, the probability `n / 65535` of its bits n, so 0 and 1 are exact.
type Probability16 uint16

// Probability16Of gets the probability nearest to the value, clamped to 0 and 1, where NaN is 0.
func Probability16Of(v float64) Probability16 {
	return Probability16(probabilityBits(v, math.MaxUint16))
}

// Float64 gets the probability as the f64 nearest to it, which Probability16Of reads back as it.
func (p Probability16) Float64() float64 {
	return float64(p) / math.MaxUint16
}

// String gets the text of the f64 of the probability.
func (p Probability16) String() string {
	return strconv.FormatFloat(p.Float64(), 'g', -1, 64)
}

// Probability32 is a p32, the probability `n / 4294967295` of its bits n, so 0 and 1 are exact.
type Probability32 uint32

// Probability32Of gets the probability nearest to the value, clamped to 0 and 1, where NaN is 0.
func Probability32Of(v float64) Probability32 {
	return Probability32(probabilityBits(v, math.MaxUint32))
}

// Float64 gets the probability as the f64 nearest to it, which Probability32Of reads back as it.
func (p Probability32) Float64() float64 {
	return float64(p) / math.MaxUint32
}

// String gets the text of the f64 of the probability.
func (p Probability32) String() string {
	return strconv.FormatFloat(p.Float64(), 'g', -1, 64)
}

// probabilityBits gets the bits of the probability nearest to the value, of the most bits.
//
// The value is clamped to 0 and 1, NaN is 0, and a tie rounds away from 0.
func probabilityBits(v, most float64) uint32 {
	if v != v || v < 0 {
		return 0
	}
	return uint32(math.Round(min(v, 1) * most))
}
