package protopacket

import (
	"math"
	"math/big"
	"math/bits"
)

// The sign, the exponent and the NaN bits of an f16, and of the high half of an f128.
const (
	f16Sign    uint16 = 0x8000
	f16ExpMask uint16 = 0x7C00
	f16NaN     uint16 = 0x7E00

	f128Sign    uint64 = 0x8000_0000_0000_0000
	f128ExpMask uint64 = 0x7FFF_0000_0000_0000
	f128NaN     uint64 = 0x7FFF_8000_0000_0000
)

// Float16 is an f16, kept as its IEEE 754 bits.
//
// It has one NaN and one zero, so -0.0 is 0.0, and it is ordered by number with the NaN last.
// The zero value is 0.0.
type Float16 struct {
	bits uint16
}

// Float16From gets the f16 nearest to the value, with ties to even.
//
// A value past the largest f16 is infinite, and any NaN is the NaN.
func Float16From(v float64) Float16 {
	if v != v {
		return Float16{bits: f16NaN}
	}
	b := math.Float64bits(v)
	sign := uint16(b>>63) << 15
	exp := int(b >> 52 & 0x7FF)
	switch exp {
	case 0x7FF:
		return Float16{bits: sign | f16ExpMask}
	case 0:
		return Float16{}
	}
	return float16Normalized(sign | float16Magnitude(exp-1023, b&(1<<52-1)|1<<52))
}

// float16Magnitude gets the bits of the magnitude of `significand * 2^(exp - 52)`, with ties to even.
//
// The significand has its 53rd bit set.
func float16Magnitude(exp int, significand uint64) uint16 {
	if exp > 15 {
		return f16ExpMask
	}
	shift := 42
	if exp < -14 {
		shift = 28 - exp
	}
	if shift > 53 {
		return 0
	}
	quotient := significand >> shift
	rest := significand & (1<<shift - 1)
	half := uint64(1) << (shift - 1)
	if rest > half || rest == half && quotient&1 == 1 {
		quotient++
	}
	if exp >= -14 {
		quotient += uint64(exp+14) << 10
	}
	return uint16(quotient)
}

// Float16FromBits gets the f16 of the bits, or fails when they are -0.0 or a NaN but the NaN.
func Float16FromBits(b uint16) (Float16, bool) {
	if b == f16Sign || b&^f16Sign > f16ExpMask && b != f16NaN {
		return Float16{}, false
	}
	return Float16{bits: b}, true
}

// float16Normalized gets the f16 of the bits, with -0.0 as 0.0 and any NaN as the NaN.
func float16Normalized(b uint16) Float16 {
	switch {
	case b&^f16Sign > f16ExpMask:
		return Float16{bits: f16NaN}
	case b == f16Sign:
		return Float16{}
	default:
		return Float16{bits: b}
	}
}

// Bits gets the bits.
func (f Float16) Bits() uint16 {
	return f.bits
}

// IsNaN checks if the float is the NaN.
func (f Float16) IsNaN() bool {
	return f.bits == f16NaN
}

// IsFinite checks if the float is neither infinite nor the NaN.
func (f Float16) IsFinite() bool {
	return f.bits&f16ExpMask != f16ExpMask
}

// Float64 gets the float as an f64, which is exact.
func (f Float16) Float64() float64 {
	exp := int(f.bits & f16ExpMask >> 10)
	fraction := uint64(f.bits & 0x3FF)
	var magnitude float64
	switch exp {
	case 0x1F:
		magnitude = math.Inf(1)
		if fraction != 0 {
			return math.NaN()
		}
	case 0:
		magnitude = math.Ldexp(float64(fraction), -24)
	default:
		magnitude = math.Float64frombits(uint64(exp-15+1023)<<52 | fraction<<42)
	}
	if f.bits&f16Sign != 0 {
		return -magnitude
	}
	return magnitude
}

// Float32 gets the float as an f32, which is exact.
func (f Float16) Float32() float32 {
	return float32(f.Float64())
}

// shortest gets the shortest f64 that is read back as the float. (ex: 0.1)
//
// It uses the exact IEEE 754 rounding interval so asymmetric powers of 2 stay minimal.
func (f Float16) shortest() float64 {
	v := f.Float64()
	if !f.IsFinite() || v == 0 {
		return v
	}
	magBits := f.bits & 0x7FFF
	isEven := magBits&1 == 0
	expField := int(magBits >> 10)
	frac := uint64(magBits & 0x03FF)
	var sig uint64
	var bitExp int
	if expField == 0 {
		sig = frac
		bitExp = 1 - 15 - 10
	} else {
		sig = frac | (1 << 10)
		bitExp = expField - 15 - 10
	}
	asymmetric := expField > 1 && frac == 0
	var rVal, dLo, dHi uint64
	var commonExp int
	if asymmetric {
		rVal, dLo, dHi, commonExp = sig<<2, 1, 2, bitExp-2
	} else {
		rVal, dLo, dHi, commonExp = sig<<1, 1, 1, bitExp-1
	}

	s := uint64(1)
	if commonExp >= 0 {
		rVal <<= uint(commonExp)
		dLo <<= uint(commonExp)
		dHi <<= uint(commonExp)
	} else {
		s <<= uint(-commonExp)
	}

	k := 0
	hi := rVal + dHi
	for hi > 10*s || (isEven && hi == 10*s) {
		s *= 10
		k++
	}
	for hi < s || (!isEven && hi == s) {
		rVal *= 10
		dLo *= 10
		dHi *= 10
		hi = rVal + dHi
		k--
	}

	var digits uint64
	for {
		digit := rVal / s
		rVal %= s
		lowOk := rVal < dLo || (isEven && rVal == dLo)
		highOk := rVal+dHi > s || (isEven && rVal+dHi == s)
		switch {
		case !lowOk && !highOk:
			digits = digits*10 + digit
			rVal *= 10
			dLo *= 10
			dHi *= 10
			k--
		case lowOk && !highOk:
			digits = digits*10 + digit
			goto done
		case !lowOk && highOk:
			digits = digits*10 + digit + 1
			goto done
		default:
			twoR := rVal * 2
			var chosen uint64
			switch {
			case twoR < s:
				chosen = digit
			case twoR > s:
				chosen = digit + 1
			default:
				chosen = digit + (digit & 1)
			}
			digits = digits*10 + chosen
			goto done
		}
	}
done:
	var mag float64
	if k >= 0 {
		mag = float64(digits) * pow10Float64(k)
	} else {
		mag = float64(digits) / pow10Float64(-k)
	}
	if f.bits&f16Sign != 0 {
		return -mag
	}
	return mag
}

// pow10Float64 computes 10^exp as a float64.
func pow10Float64(exp int) float64 {
	result := 1.0
	factor := 10.0
	for exp > 0 {
		if exp&1 != 0 {
			result *= factor
		}
		exp >>= 1
		if exp > 0 {
			factor *= factor
		}
	}
	return result
}

// Compare compares the float with another, by number with the NaN last.
func (f Float16) Compare(other Float16) int {
	return compareOrdered(f.orderKey(), other.orderKey())
}

// orderKey gets the key whose order is the order of the float.
//
// The bits of a negative float are flipped, and a positive float gets its sign bit.
func (f Float16) orderKey() uint16 {
	if f.bits&f16Sign != 0 {
		return ^f.bits
	}
	return f.bits | f16Sign
}

// String gets the text of the shortest number, like its JSON. (ex: 0.1, 65500.0, NaN)
func (f Float16) String() string {
	return floatName(appendFloatValue(nil, f.shortest(), 64))
}

// Float128 is an f128, kept as its IEEE 754 bits.
//
// It has one NaN and one zero, so -0.0 is 0.0, and it is ordered by number with the NaN last.
// The zero value is 0.0.
type Float128 struct {
	bits Uint128
}

// The f128 exponents, of its bias and of the lowest bit of a subnormal float. (2^-16494)
const (
	f128Bias      = 16383
	f128MinBitExp = 1 - f128Bias - 112
)

// Float128From gets the f128 of the value, which is exact.
//
// Any NaN is the NaN, and -0.0 is 0.0.
func Float128From(v float64) Float128 {
	b := math.Float64bits(v)
	sign := b >> 63 << 63
	exp := b >> 52 & 0x7FF
	fraction := b & (1<<52 - 1)
	var magnitude Uint128
	switch {
	case exp == 0x7FF:
		magnitude = Uint128{Hi: f128ExpMask, Lo: fraction}
	case exp == 0 && fraction == 0:
	case exp == 0:
		top := 63 - bits.LeadingZeros64(fraction)
		magnitude = shiftLeft128(fraction&^(1<<top), 112-top)
		magnitude.Hi |= uint64(top-1074+f128Bias) << 48
	default:
		magnitude = Uint128{Hi: (exp-1023+f128Bias)<<48 | fraction>>4, Lo: fraction << 60}
	}
	magnitude.Hi |= sign
	return float128Normalized(magnitude)
}

// shiftLeft128 gets the u128 of the value shifted left by the shift, which is from 61 to 112.
func shiftLeft128(v uint64, shift int) Uint128 {
	if shift >= 64 {
		return Uint128{Hi: v << (shift - 64)}
	}
	return Uint128{Hi: v >> (64 - shift), Lo: v << shift}
}

// Float128FromBits gets the f128 of the bits, or fails when they are -0.0 or a NaN but the NaN.
func Float128FromBits(b Uint128) (Float128, bool) {
	if b.Hi == f128Sign && b.Lo == 0 || isNaN128(b) && b != (Uint128{Hi: f128NaN}) {
		return Float128{}, false
	}
	return Float128{bits: b}, true
}

// isNaN128 checks if the bits of an f128 are any NaN.
func isNaN128(b Uint128) bool {
	magnitude := b.Hi &^ f128Sign
	return magnitude > f128ExpMask || magnitude == f128ExpMask && b.Lo != 0
}

// float128Normalized gets the f128 of the bits, with -0.0 as 0.0 and any NaN as the NaN.
func float128Normalized(b Uint128) Float128 {
	switch {
	case isNaN128(b):
		return Float128{bits: Uint128{Hi: f128NaN}}
	case b.Hi == f128Sign && b.Lo == 0:
		return Float128{}
	default:
		return Float128{bits: b}
	}
}

// Bits gets the bits.
func (f Float128) Bits() Uint128 {
	return f.bits
}

// IsNaN checks if the float is the NaN.
func (f Float128) IsNaN() bool {
	return f.bits == Uint128{Hi: f128NaN}
}

// IsFinite checks if the float is neither infinite nor the NaN.
func (f Float128) IsFinite() bool {
	return f.bits.Hi&f128ExpMask != f128ExpMask
}

// isNegative checks if the float is less than 0.
func (f Float128) isNegative() bool {
	return f.bits.Hi&f128Sign != 0
}

// parts gets the integer significand and the exponent of its lowest bit, of a finite float.
//
// The float is `significand * 2^exp`, without its sign.
func (f Float128) parts() (*big.Int, int) {
	exp := int(f.bits.Hi & f128ExpMask >> 48)
	significand := new(big.Int).SetUint64(f.bits.Hi & (1<<48 - 1))
	significand.Lsh(significand, 64).Or(significand, new(big.Int).SetUint64(f.bits.Lo))
	if exp == 0 {
		return significand, f128MinBitExp
	}
	return significand.SetBit(significand, 112, 1), exp - 1 + f128MinBitExp
}

// Float64 gets the f64 nearest to the float, with ties to even.
//
// A float past the largest f64 is infinite.
func (f Float128) Float64() float64 {
	var v float64
	switch {
	case f.IsNaN():
		return math.NaN()
	case !f.IsFinite():
		v = math.Inf(1)
	default:
		significand, exp := f.parts()
		v, _ = new(big.Float).SetMantExp(new(big.Float).SetInt(significand), exp).Float64()
	}
	if f.isNegative() {
		return -v
	}
	return v
}

// Compare compares the float with another, by number with the NaN last.
func (f Float128) Compare(other Float128) int {
	return f.orderKey().Compare(other.orderKey())
}

// orderKey gets the key whose order is the order of the float.
//
// The bits of a negative float are flipped, and a positive float gets its sign bit.
func (f Float128) orderKey() Uint128 {
	if f.isNegative() {
		return Uint128{Hi: ^f.bits.Hi, Lo: ^f.bits.Lo}
	}
	return Uint128{Hi: f.bits.Hi | f128Sign, Lo: f.bits.Lo}
}

// String gets the shortest decimal text that is read back as the float, like an f64 in JSON.
//
// The text of a float that isn't finite is NaN, Infinity or -Infinity.
func (f Float128) String() string {
	switch {
	case f.IsNaN():
		return "NaN"
	case f.IsFinite():
		significand, exp := f.parts()
		return f.shortest(significand, exp).text()
	case f.isNegative():
		return "-Infinity"
	default:
		return "Infinity"
	}
}

// ParseFloat128 parses the text of a float, which is the f128 nearest to it with ties to even.
//
// The text is a decimal number, NaN, Infinity or -Infinity. (ex: -1.25e-3)
// A number past the largest float is infinite, and trailing digits past full precision fold into a sticky digit.
func ParseFloat128(text string) (Float128, bool) {
	switch text {
	case "NaN":
		return Float128{bits: Uint128{Hi: f128NaN}}, true
	case "Infinity":
		return Float128{bits: Uint128{Hi: f128ExpMask}}, true
	case "-Infinity":
		return Float128{bits: Uint128{Hi: f128Sign | f128ExpMask}}, true
	}
	d, ok := parseDecimal(text)
	if !ok {
		return Float128{}, false
	}
	return float128Of(d), true
}

// floatName gets the text of a float in JSON, without the quotes of a name. (ex: NaN)
func floatName(text []byte) string {
	if len(text) > 0 && text[0] == '"' {
		return string(text[1 : len(text)-1])
	}
	return string(text)
}
