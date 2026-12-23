package protopacket

import (
	"math/bits"
	"strconv"
	"strings"
)

// Digits is a number of digits, the precision or the scale of a fixed-point decimal.
//
// The types D0 to D38 are the numbers of digits. (ex: Fixed64[D10, D2] is a fixed<10, 2>)
type Digits interface {
	// Digits gets the number of digits.
	Digits() int
}

// The numbers of digits from 0 to 38, as types.
type (
	D0  struct{}
	D1  struct{}
	D2  struct{}
	D3  struct{}
	D4  struct{}
	D5  struct{}
	D6  struct{}
	D7  struct{}
	D8  struct{}
	D9  struct{}
	D10 struct{}
	D11 struct{}
	D12 struct{}
	D13 struct{}
	D14 struct{}
	D15 struct{}
	D16 struct{}
	D17 struct{}
	D18 struct{}
	D19 struct{}
	D20 struct{}
	D21 struct{}
	D22 struct{}
	D23 struct{}
	D24 struct{}
	D25 struct{}
	D26 struct{}
	D27 struct{}
	D28 struct{}
	D29 struct{}
	D30 struct{}
	D31 struct{}
	D32 struct{}
	D33 struct{}
	D34 struct{}
	D35 struct{}
	D36 struct{}
	D37 struct{}
	D38 struct{}
)

func (D0) Digits() int  { return 0 }
func (D1) Digits() int  { return 1 }
func (D2) Digits() int  { return 2 }
func (D3) Digits() int  { return 3 }
func (D4) Digits() int  { return 4 }
func (D5) Digits() int  { return 5 }
func (D6) Digits() int  { return 6 }
func (D7) Digits() int  { return 7 }
func (D8) Digits() int  { return 8 }
func (D9) Digits() int  { return 9 }
func (D10) Digits() int { return 10 }
func (D11) Digits() int { return 11 }
func (D12) Digits() int { return 12 }
func (D13) Digits() int { return 13 }
func (D14) Digits() int { return 14 }
func (D15) Digits() int { return 15 }
func (D16) Digits() int { return 16 }
func (D17) Digits() int { return 17 }
func (D18) Digits() int { return 18 }
func (D19) Digits() int { return 19 }
func (D20) Digits() int { return 20 }
func (D21) Digits() int { return 21 }
func (D22) Digits() int { return 22 }
func (D23) Digits() int { return 23 }
func (D24) Digits() int { return 24 }
func (D25) Digits() int { return 25 }
func (D26) Digits() int { return 26 }
func (D27) Digits() int { return 27 }
func (D28) Digits() int { return 28 }
func (D29) Digits() int { return 29 }
func (D30) Digits() int { return 30 }
func (D31) Digits() int { return 31 }
func (D32) Digits() int { return 32 }
func (D33) Digits() int { return 33 }
func (D34) Digits() int { return 34 }
func (D35) Digits() int { return 35 }
func (D36) Digits() int { return 36 }
func (D37) Digits() int { return 37 }
func (D38) Digits() int { return 38 }

// digitsOf gets the number of digits of the type.
func digitsOf[D Digits]() int {
	var d D
	return d.Digits()
}

// isFixedType checks if the precision is from 1 to the most of its integer, and the scale is from 0
// to it.
func isFixedType[P, S Digits](most int) bool {
	precision := digitsOf[P]()
	scale := digitsOf[S]()
	return precision >= 1 && precision <= most && scale >= 0 && scale <= precision
}

// Fixed64 is a fixed<P, S> of at most 18 digits, a decimal kept as an int64 times 10^S.
//
// Its scaled integer has at most P digits, so it is from -(10^P - 1) to 10^P - 1.
// The zero value is 0, and it is ordered by number.
type Fixed64[P, S Digits] struct {
	scaled int64
}

// Fixed64Of creates the decimal `scaled / 10^S`, or fails when the scaled integer has more than P digits.
func Fixed64Of[P, S Digits](scaled int64) (Fixed64[P, S], bool) {
	if !isFixedType[P, S](18) || !isFixed64(scaled, digitsOf[P]()) {
		return Fixed64[P, S]{}, false
	}
	return Fixed64[P, S]{scaled: scaled}, true
}

// ParseFixed64 parses the decimal text, which has no more digits after the point than S.
//
// The text is an optional '-', digits, and then an optional '.' and digits. Nothing is rounded.
func ParseFixed64[P, S Digits](text string) (Fixed64[P, S], bool) {
	if !isFixedType[P, S](18) {
		return Fixed64[P, S]{}, false
	}
	negative, digits, ok := parseFixedText(text, digitsOf[S]())
	if !ok {
		return Fixed64[P, S]{}, false
	}
	magnitude, err := strconv.ParseUint(digits, 10, 63)
	if err != nil || !isFixed64(int64(magnitude), digitsOf[P]()) {
		return Fixed64[P, S]{}, false
	}
	if negative {
		return Fixed64[P, S]{scaled: -int64(magnitude)}, true
	}
	return Fixed64[P, S]{scaled: int64(magnitude)}, true
}

// isFixed64 checks if the scaled integer has at most the precision of digits, from 1 to 18.
func isFixed64(scaled int64, precision int) bool {
	most := int64(1)
	for range precision {
		most *= 10
	}
	return scaled > -most && scaled < most
}

// Scaled gets the scaled integer, which is the decimal times 10^S.
func (f Fixed64[P, S]) Scaled() int64 {
	return f.scaled
}

// Float64 gets the f64 nearest to the decimal.
func (f Fixed64[P, S]) Float64() float64 {
	v, _ := strconv.ParseFloat(f.String(), 64)
	return v
}

// Compare compares the decimal with another.
func (f Fixed64[P, S]) Compare(other Fixed64[P, S]) int {
	return compareOrdered(f.scaled, other.scaled)
}

// String gets the text of the decimal, with exactly S digits after the point. (ex: 12.50, -0.05)
func (f Fixed64[P, S]) String() string {
	if f.scaled < 0 {
		return fixedText(true, strconv.FormatUint(uint64(-f.scaled), 10), digitsOf[S]())
	}
	return fixedText(false, strconv.FormatUint(uint64(f.scaled), 10), digitsOf[S]())
}

// Fixed128 is a fixed<P, S> of 19 to 38 digits, a decimal kept as an i128 times 10^S.
//
// Its scaled integer has at most P digits, so it is from -(10^P - 1) to 10^P - 1.
// The zero value is 0, and it is ordered by number.
type Fixed128[P, S Digits] struct {
	scaled Int128
}

// Fixed128Of creates the decimal `scaled / 10^S`, or fails when the scaled integer has more than P digits.
func Fixed128Of[P, S Digits](scaled Int128) (Fixed128[P, S], bool) {
	if !isFixedType[P, S](38) || !isFixed128(scaled, digitsOf[P]()) {
		return Fixed128[P, S]{}, false
	}
	return Fixed128[P, S]{scaled: scaled}, true
}

// ParseFixed128 parses the decimal text, which has no more digits after the point than S.
//
// The text is an optional '-', digits, and then an optional '.' and digits. Nothing is rounded.
func ParseFixed128[P, S Digits](text string) (Fixed128[P, S], bool) {
	if !isFixedType[P, S](38) {
		return Fixed128[P, S]{}, false
	}
	negative, digits, ok := parseFixedText(text, digitsOf[S]())
	if !ok {
		return Fixed128[P, S]{}, false
	}
	hi, lo, ok := parseUint128(digits)
	if !ok || hi>>63 != 0 {
		return Fixed128[P, S]{}, false
	}
	scaled := Int128{Hi: int64(hi), Lo: lo}
	if negative {
		scaled = negate128(scaled)
	}
	if !isFixed128(scaled, digitsOf[P]()) {
		return Fixed128[P, S]{}, false
	}
	return Fixed128[P, S]{scaled: scaled}, true
}

// isFixed128 checks if the scaled integer has at most the precision of digits, from 1 to 38.
func isFixed128(scaled Int128, precision int) bool {
	most := pow10Int128(precision)
	return scaled.Compare(most) < 0 && negate128(most).Compare(scaled) < 0
}

// pow10Int128 gets 10^n, for n up to 38.
func pow10Int128(n int) Int128 {
	var hi, lo uint64 = 0, 1
	for range n {
		top, low := bits.Mul64(lo, 10)
		hi, lo = hi*10+top, low
	}
	return Int128{Hi: int64(hi), Lo: lo}
}

// negate128 gets the negative of the i128.
func negate128(v Int128) Int128 {
	lo, borrow := bits.Sub64(0, v.Lo, 0)
	hi, _ := bits.Sub64(0, uint64(v.Hi), borrow)
	return Int128{Hi: int64(hi), Lo: lo}
}

// Scaled gets the scaled integer, which is the decimal times 10^S.
func (f Fixed128[P, S]) Scaled() Int128 {
	return f.scaled
}

// Float64 gets the f64 nearest to the decimal.
func (f Fixed128[P, S]) Float64() float64 {
	v, _ := strconv.ParseFloat(f.String(), 64)
	return v
}

// Compare compares the decimal with another.
func (f Fixed128[P, S]) Compare(other Fixed128[P, S]) int {
	return f.scaled.Compare(other.scaled)
}

// String gets the text of the decimal, with exactly S digits after the point. (ex: 12.50, -0.05)
func (f Fixed128[P, S]) String() string {
	text := f.scaled.String()
	magnitude := strings.TrimPrefix(text, "-")
	return fixedText(len(magnitude) != len(text), magnitude, digitsOf[S]())
}

// fixedText gets the text of the decimal of the magnitude's digits, with the scale of digits after the point.
//
// There is one 0 before the point at least, and no point when the scale is 0.
func fixedText(negative bool, magnitude string, scale int) string {
	if len(magnitude) <= scale {
		magnitude = strings.Repeat("0", scale+1-len(magnitude)) + magnitude
	}
	integer, fraction := magnitude[:len(magnitude)-scale], magnitude[len(magnitude)-scale:]
	sign := ""
	if negative {
		sign = "-"
	}
	if fraction == "" {
		return sign + integer
	}
	return sign + integer + "." + fraction
}

// parseFixedText parses the text of a decimal with at most the scale of digits after the point.
//
// It gets the sign, and the digits with the point removed and zeros added to the scale.
func parseFixedText(text string, scale int) (bool, string, bool) {
	negative := strings.HasPrefix(text, "-")
	if negative {
		text = text[1:]
	}
	integer, fraction, hasPoint := strings.Cut(text, ".")
	if integer == "" || !IsDigits([]byte(integer)) || fraction != "" && !IsDigits([]byte(fraction)) {
		return false, "", false
	}
	if hasPoint && (fraction == "" || len(fraction) > scale) {
		return false, "", false
	}
	pad := scale - len(fraction)
	integer = strings.TrimLeft(integer, "0")
	if integer == "" {
		fraction = strings.TrimLeft(fraction, "0")
		if fraction == "" {
			return negative, "0", true
		}
		return negative, fraction + strings.Repeat("0", pad), true
	}
	return negative, integer + fraction + strings.Repeat("0", pad), true
}
