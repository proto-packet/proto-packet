package protopacket

import (
	"math"
	"math/big"
	"strconv"
	"strings"
)

// The text of an f128 is its shortest decimal that is read back as the float.
// It uses exact interval arithmetic on big integers to extract the shortest digits in one pass.

// The limits of the decimals of an f128.
const (
	// f128MaxSciExp is the largest exponent of the first digit of a finite f128.
	f128MaxSciExp int64 = 4932

	// f128MinSciExp is the exponent of the first digit below which an f128 is 0.
	f128MinSciExp int64 = -4967

	// decimalMaxDigits is the maximum number of exact significant digits retained before sticky truncation.
	decimalMaxDigits = 11_600

	// decimalMaxExp is the largest exponent of a parsed number, which a larger one is clamped to.
	decimalMaxExp int64 = 1_000_000

	// decimalMaxRawExp is the bound on the raw parsed exponent before adding the decimal-point shift.
	decimalMaxRawExp int64 = 1_000_000_000_000
)

// decimal is a decimal number, its digits times 10^exp.
//
// The digits are ASCII, with no leading and no trailing zeros, so 0 has no digits.
type decimal struct {
	negative bool
	digits   string
	exp      int64
}

// newDecimal creates the decimal of the digits times 10^exp, with the zeros at either end removed.
func newDecimal(negative bool, digits string, exp int64) decimal {
	trimmed := strings.TrimRight(digits, "0")
	exp += int64(len(digits) - len(trimmed))
	return decimal{negative: negative, digits: strings.TrimLeft(trimmed, "0"), exp: exp}
}

// parseDecimal parses the text of a number. (ex: -1.25e-3)
//
// The text is an optional '-', digits, an optional '.' and digits, and an optional exponent.
// The exponent is an 'e' or an 'E', an optional sign and digits.
// Leading and trailing zeros are trimmed on the input slices before allocation.
// Significant digits past decimalMaxDigits are folded into a trailing sticky '1'.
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
	rawExp, ok := parseExp(text)
	if !ok {
		return decimal{}, false
	}

	intStart := 0
	for intStart < len(integer) && integer[intStart] == '0' {
		intStart++
	}
	fracEnd := len(fraction)
	for fracEnd > 0 && fraction[fracEnd-1] == '0' {
		fracEnd--
	}

	var head, tail string
	var shift int64
	if intStart < len(integer) {
		if fracEnd > 0 {
			head = integer[intStart:]
			tail = fraction[:fracEnd]
			shift = -int64(fracEnd)
		} else {
			intEnd := len(integer)
			for intEnd > intStart && integer[intEnd-1] == '0' {
				intEnd--
			}
			head = integer[intStart:intEnd]
			shift = int64(len(integer) - intEnd)
		}
	} else if fracEnd > 0 {
		fracStart := 0
		for fracStart < fracEnd && fraction[fracStart] == '0' {
			fracStart++
		}
		head = fraction[fracStart:fracEnd]
		shift = -int64(fracEnd)
	} else {
		return decimal{negative: negative}, true
	}

	totalLen := len(head) + len(tail)
	var digits string
	var extraExp int64
	if totalLen <= decimalMaxDigits {
		digits = head + tail
	} else {
		takeHead := min(len(head), decimalMaxDigits)
		takeTail := decimalMaxDigits - takeHead
		buf := make([]byte, decimalMaxDigits+1)
		copy(buf, head[:takeHead])
		copy(buf[takeHead:], tail[:takeTail])
		buf[decimalMaxDigits] = '1'
		digits = string(buf)
		extraExp = int64(totalLen - (decimalMaxDigits + 1))
	}
	netExp := rawExp + shift + extraExp
	exp := min(max(netExp, -decimalMaxExp), decimalMaxExp)
	return decimal{negative: negative, digits: digits, exp: exp}, true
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
func parseExp(text string) (int64, bool) {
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
	var exp int64
	for i := 0; i < len(digits); i++ {
		exp = min(exp*10+int64(digits[i]-'0'), decimalMaxRawExp)
	}
	if negative {
		return -exp, true
	}
	return exp, true
}

// sciExp gets the exponent of the first digit in scientific notation. (ex: 2 for 123)
func (d decimal) sciExp() int64 {
	return d.exp + int64(len(d.digits)) - 1
}

// text gets the text of the number, laid out like the text of an f64 in JSON.
//
//   - A number with its first digit from 1e-5 to 1e15 has no exponent. (ex: 0.00125)
//   - A whole number of those ends with .0, and so does 0. (ex: 1200.0)
//   - Any other number has one digit before the point and an exponent. (ex: 1.5e+16)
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
		return sign + d.digits[:1] + point + d.digits[1:] + "e" + expSign + strconv.FormatInt(exp, 10)
	case d.exp >= 0:
		return sign + d.digits + strings.Repeat("0", int(d.exp)) + ".0"
	case sciExp >= 0:
		return sign + d.digits[:int(sciExp)+1] + "." + d.digits[int(sciExp)+1:]
	default:
		return sign + "0." + strings.Repeat("0", int(-sciExp)-1) + d.digits
	}
}

// pow10 gets 10^n.
func pow10(n int64) *big.Int {
	return new(big.Int).Exp(big.NewInt(10), big.NewInt(n), nil)
}

// shortest gets the shortest decimal of the float of the significand and the exponent of its lowest
// bit.
func (f Float128) shortest(significand *big.Int, bitExp int) decimal {
	negative := f.isNegative()
	if significand.Sign() == 0 {
		return decimal{}
	}
	isEven := significand.Bit(0) == 0
	oneShift112 := new(big.Int).Lsh(big.NewInt(1), 112)
	asymmetric := significand.Cmp(oneShift112) == 0 && bitExp > f128MinBitExp

	var rVal, dLo, dHi *big.Int
	var commonExp int
	if asymmetric {
		rVal = new(big.Int).Lsh(significand, 2)
		dLo = big.NewInt(1)
		dHi = big.NewInt(2)
		commonExp = bitExp - 2
	} else {
		rVal = new(big.Int).Lsh(significand, 1)
		dLo = big.NewInt(1)
		dHi = big.NewInt(1)
		commonExp = bitExp - 1
	}

	hiNum := new(big.Int).Add(rVal, dHi)
	topHi := float64(hiNum.BitLen() - 1 + commonExp)
	k := int64(math.Floor(topHi * math.Log10(2)))

	s := big.NewInt(1)
	if commonExp >= 0 {
		shift := uint(commonExp)
		rVal.Lsh(rVal, shift)
		dLo.Lsh(dLo, shift)
		dHi.Lsh(dHi, shift)
	} else {
		s.Lsh(s, uint(-commonExp))
	}
	if k >= 0 {
		s.Mul(s, pow10(k))
	} else {
		p := pow10(-k)
		rVal.Mul(rVal, p)
		dLo.Mul(dLo, p)
		dHi.Mul(dHi, p)
	}

	ten := big.NewInt(10)
	hi := new(big.Int)
	tenS := new(big.Int)
	for {
		hi.Add(rVal, dHi)
		tenS.Mul(s, ten)
		if cmpTen := hi.Cmp(tenS); cmpTen > 0 || (isEven && cmpTen == 0) {
			s.Set(tenS)
			k++
		} else if cmpS := hi.Cmp(s); cmpS < 0 || (!isEven && cmpS == 0) {
			rVal.Mul(rVal, ten)
			dLo.Mul(dLo, ten)
			dHi.Mul(dHi, ten)
			k--
		} else {
			break
		}
	}

	digits := make([]byte, 0, 36)
	q := new(big.Int)
	hiRem := new(big.Int)
	for {
		q.QuoRem(rVal, s, rVal)
		digit := byte(q.Uint64())
		cmpLow := rVal.Cmp(dLo)
		lowOk := cmpLow < 0 || (isEven && cmpLow == 0)
		hiRem.Add(rVal, dHi)
		cmpHigh := hiRem.Cmp(s)
		highOk := cmpHigh > 0 || (isEven && cmpHigh == 0)
		switch {
		case !lowOk && !highOk:
			digits = append(digits, '0'+digit)
			rVal.Mul(rVal, ten)
			dLo.Mul(dLo, ten)
			dHi.Mul(dHi, ten)
			k--
		case lowOk && !highOk:
			digits = append(digits, '0'+digit)
			return newDecimal(negative, string(digits), k)
		case !lowOk && highOk:
			digits = append(digits, '0'+digit+1)
			return newDecimal(negative, string(digits), k)
		default:
			rVal.Lsh(rVal, 1)
			var chosen byte
			switch rVal.Cmp(s) {
			case -1:
				chosen = digit
			case 1:
				chosen = digit + 1
			default:
				chosen = digit + (digit & 1)
			}
			digits = append(digits, '0'+chosen)
			return newDecimal(negative, string(digits), k)
		}
	}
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
