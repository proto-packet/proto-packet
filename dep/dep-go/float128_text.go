package protopacket

import (
	"math"
	"math/big"
	"strconv"
	"strings"
)

// The text of an f128 is its shortest decimal that is read back as the float.
// The math is exact, with integers of any size, so it is slow but never wrong.

// The limits of the decimals of an f128.
const (
	// f128MaxDigits is the most significant digits any f128 needs to be read back as itself.
	f128MaxDigits = 36

	// f128MaxSciExp is the largest exponent of the first digit of a finite f128.
	f128MaxSciExp = 4932

	// f128MinSciExp is the exponent of the first digit below which an f128 is 0.
	f128MinSciExp = -4967

	// decimalMaxDigits is the most significant digits of a parsed number, whose math is slow.
	decimalMaxDigits = 1000

	// decimalMaxExp is the largest exponent of a parsed number, which a larger one is clamped to.
	decimalMaxExp = 1_000_000
)

// decimal is a decimal number, its digits times 10^exp.
//
// The digits are ASCII, with no leading & no trailing zeros, so 0 has no digits.
type decimal struct {
	negative bool
	digits   string
	exp      int
}

// newDecimal creates the decimal of the digits times 10^exp, with the zeros at either end removed.
func newDecimal(negative bool, digits string, exp int) decimal {
	trimmed := strings.TrimRight(digits, "0")
	exp += len(digits) - len(trimmed)
	return decimal{negative: negative, digits: strings.TrimLeft(trimmed, "0"), exp: exp}
}

// parseDecimal parses the text of a number. (ex: -1.25e-3)
//
// The text is an optional '-', digits, an optional '.' & digits, & an optional exponent.
// The exponent is an 'e' or an 'E', an optional sign & digits.
func parseDecimal(text string) (decimal, bool) {
	negative := strings.HasPrefix(text, "-")
	if negative {
		text = text[1:]
	}
	integer, text := splitDigits(text)
	if integer == "" {
		return decimal{}, false
	}
	fraction := ""
	if strings.HasPrefix(text, ".") {
		if fraction, text = splitDigits(text[1:]); fraction == "" {
			return decimal{}, false
		}
	}
	exp, ok := parseExp(text)
	if !ok {
		return decimal{}, false
	}
	d := newDecimal(negative, integer+fraction, exp-len(fraction))
	return d, len(d.digits) <= decimalMaxDigits
}

// splitDigits splits the leading ASCII digits from the text.
func splitDigits(text string) (string, string) {
	n := 0
	for n < len(text) && text[n] >= '0' && text[n] <= '9' {
		n++
	}
	return text[:n], text[n:]
}

// parseExp parses the exponent of a number, which is empty when there is none.
func parseExp(text string) (int, bool) {
	if text == "" {
		return 0, true
	}
	if text[0] != 'e' && text[0] != 'E' {
		return 0, false
	}
	text = text[1:]
	negative := strings.HasPrefix(text, "-")
	if negative || strings.HasPrefix(text, "+") {
		text = text[1:]
	}
	digits, rest := splitDigits(text)
	if digits == "" || rest != "" {
		return 0, false
	}
	exp := 0
	for _, c := range []byte(digits) {
		exp = min(exp*10+int(c-'0'), decimalMaxExp)
	}
	if negative {
		return -exp, true
	}
	return exp, true
}

// sciExp gets the exponent of the first digit in scientific notation. (ex: 2 for 123)
func (d decimal) sciExp() int {
	return d.exp + len(d.digits) - 1
}

// text gets the text of the number, laid out like the text of an f64 in JSON.
//
//   - A number with its first digit from 1e-5 to 1e15 has no exponent. (ex: 0.00125)
//   - A whole number of those ends with .0, & so does 0. (ex: 1200.0)
//   - Any other number has one digit before the point & an exponent. (ex: 1.5e+16)
func (d decimal) text() string {
	sign := ""
	if d.negative {
		sign = "-"
	}
	if d.digits == "" {
		return sign + "0.0"
	}
	sciExp := d.sciExp()
	switch {
	case sciExp < -5 || sciExp > 15:
		point := ""
		if len(d.digits) > 1 {
			point = "."
		}
		expSign := "+"
		if sciExp < 0 {
			expSign = "-"
		}
		exp := max(sciExp, -sciExp)
		return sign + d.digits[:1] + point + d.digits[1:] + "e" + expSign + strconv.Itoa(exp)
	case d.exp >= 0:
		return sign + d.digits + strings.Repeat("0", d.exp) + ".0"
	case sciExp >= 0:
		return sign + d.digits[:sciExp+1] + "." + d.digits[sciExp+1:]
	default:
		return sign + "0." + strings.Repeat("0", -sciExp-1) + d.digits
	}
}

// pow10 gets 10^n.
func pow10(n int) *big.Int {
	return new(big.Int).Exp(big.NewInt(10), big.NewInt(int64(n)), nil)
}

// shortest gets the shortest decimal of the float of the significand & the exponent of its lowest bit.
func (f Float128) shortest(significand *big.Int, bitExp int) decimal {
	negative := f.isNegative()
	if significand.Sign() == 0 {
		return decimal{}
	}
	top := float64(significand.BitLen() - 1 + bitExp)
	sciExp := int(math.Floor(top * math.Log10(2)))
	var d decimal
	for n := 1; n <= f128MaxDigits; n++ {
		digits, exp := roundToDigits(significand, bitExp, n, &sciExp)
		d = newDecimal(negative, digits.String(), exp)
		if float128Of(d) == f {
			break
		}
	}
	return d
}

// roundToDigits rounds `significand * 2^bitExp` to the n digits, with ties to even.
//
// The sciExp is a guess of the exponent of the first digit, which is fixed in place.
// The result is the digits & the exponent of 10 they are multiplied by.
func roundToDigits(significand *big.Int, bitExp, n int, sciExp *int) (*big.Int, int) {
	low, high := pow10(n-1), pow10(n)
	for {
		exp := *sciExp - n + 1
		num, den := scaled(significand, bitExp, -exp)
		digits, rest := new(big.Int).QuoRem(num, den, new(big.Int))
		switch {
		case digits.Cmp(high) >= 0:
			*sciExp++
		case digits.Cmp(low) < 0:
			*sciExp--
		default:
			if isRoundUp(rest, den, digits) {
				digits.Add(digits, big.NewInt(1))
			}
			if digits.Cmp(high) == 0 {
				*sciExp++
				return low, exp + 1
			}
			return digits, exp
		}
	}
}

// scaled gets `significand * 2^bitExp * 10^scale` as a numerator & a denominator.
func scaled(significand *big.Int, bitExp, scale int) (*big.Int, *big.Int) {
	num, den := new(big.Int).Set(significand), big.NewInt(1)
	if bitExp >= 0 {
		num.Lsh(num, uint(bitExp))
	} else {
		den.Lsh(den, uint(-bitExp))
	}
	if scale >= 0 {
		num.Mul(num, pow10(scale))
	} else {
		den.Mul(den, pow10(-scale))
	}
	return num, den
}

// isRoundUp checks if a quotient with the rest of a division by the den rounds up, with ties to even.
func isRoundUp(rest, den, quotient *big.Int) bool {
	switch new(big.Int).Lsh(rest, 1).Cmp(den) {
	case -1:
		return false
	case 0:
		return quotient.Bit(0) == 1
	default:
		return true
	}
}

// float128Of gets the f128 nearest to the decimal, with ties to even.
func float128Of(d decimal) Float128 {
	var magnitude Uint128
	switch {
	case d.digits == "" || d.sciExp() < f128MinSciExp:
	case d.sciExp() > f128MaxSciExp:
		magnitude = Uint128{Hi: f128ExpMask}
	default:
		magnitude = nearestMagnitude(d)
	}
	if d.negative {
		magnitude.Hi |= f128Sign
	}
	return float128Normalized(magnitude)
}

// nearestMagnitude gets the bits of the magnitude nearest to the decimal, in the range of an f128.
func nearestMagnitude(d decimal) Uint128 {
	num, _ := new(big.Int).SetString(d.digits, 10)
	den := big.NewInt(1)
	if d.exp >= 0 {
		num.Mul(num, pow10(d.exp))
	} else {
		den.Mul(den, pow10(-d.exp))
	}
	bitExp := num.BitLen() - den.BitLen() - 112
	for {
		bitExp = max(bitExp, f128MinBitExp)
		shiftedNum, shiftedDen := new(big.Int).Set(num), new(big.Int).Set(den)
		if bitExp >= 0 {
			shiftedDen.Lsh(shiftedDen, uint(bitExp))
		} else {
			shiftedNum.Lsh(shiftedNum, uint(-bitExp))
		}
		quotient, rest := new(big.Int).QuoRem(shiftedNum, shiftedDen, new(big.Int))
		switch {
		case quotient.BitLen() > 113:
			bitExp++
		case quotient.BitLen() <= 112 && bitExp > f128MinBitExp:
			bitExp--
		default:
			if isRoundUp(rest, shiftedDen, quotient) {
				quotient.Add(quotient, big.NewInt(1))
			}
			return magnitudeBits(quotient, bitExp)
		}
	}
}

// magnitudeBits gets the bits of the magnitude `significand * 2^bitExp`.
//
// The significand is less than 2^113, or is 2^113 from rounding up.
// A normal significand has its 113th bit, which adds 1 to the exponent bits.
func magnitudeBits(significand *big.Int, bitExp int) Uint128 {
	b := new(big.Int).Set(significand)
	if significand.BitLen() > 112 {
		b.Add(b, new(big.Int).Lsh(big.NewInt(int64(bitExp-f128MinBitExp)), 112))
	}
	mask := new(big.Int).SetUint64(math.MaxUint64)
	magnitude := Uint128{
		Hi: new(big.Int).Rsh(b, 64).Uint64(),
		Lo: new(big.Int).And(b, mask).Uint64(),
	}
	if magnitude.Compare(Uint128{Hi: f128ExpMask}) > 0 {
		return Uint128{Hi: f128ExpMask}
	}
	return magnitude
}
