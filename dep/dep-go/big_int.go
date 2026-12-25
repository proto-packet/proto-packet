package protopacket

import (
	"math/big"
	"slices"
	"strings"
)

// BigInt is a bigint, a signed integer of any size, where nil is 0.
//
// A decoded bigint is never nil, and no method of the runtime changes one.
type BigInt = *big.Int

// maxBigIntDigits is the most digits of a bigint in JSON.
//
// A longer one takes so long to convert that it blocks a server.
const maxBigIntDigits = 4300

// maxBigIntBits is the most bits of a bigint of maxBigIntDigits digits.
const maxBigIntBits = 14285

// ParseBigInt parses the decimal text of an integer, an optional '-' and digits. (ex: -129)
func ParseBigInt(text string) (BigInt, bool) {
	negative := len(text) > 0 && text[0] == '-'
	digits := text
	if negative {
		digits = digits[1:]
	}
	if !IsDigits([]byte(digits)) {
		return nil, false
	}
	significant := strings.TrimLeft(digits, "0")
	if significant == "" {
		return new(big.Int), true
	}
	v, ok := new(big.Int).SetString(significant, 10)
	if !ok {
		return nil, false
	}
	if negative {
		v.Neg(v)
	}
	return v, true
}

// parseJSONBigInt parses the text of a bigint in JSON, which has at most maxBigIntDigits digits.
func parseJSONBigInt(text string) (BigInt, bool) {
	digits := strings.TrimLeft(strings.TrimPrefix(text, "-"), "0")
	if len(digits) > maxBigIntDigits {
		return nil, false
	}
	return ParseBigInt(text)
}

// CompareBigInt compares two integers, where nil is 0.
func CompareBigInt(a, b BigInt) int {
	switch {
	case a == nil && b == nil:
		return 0
	case a == nil:
		return -b.Sign()
	case b == nil:
		return a.Sign()
	default:
		return a.Cmp(b)
	}
}

// jsonBigIntText gets the text of a bigint in JSON, where nil is 0, unless it has too many digits.
func jsonBigIntText(v BigInt) (string, bool) {
	if v == nil {
		return "0", true
	}
	if v.BitLen() > maxBigIntBits {
		return "", false
	}
	text := v.String()
	return text, len(strings.TrimPrefix(text, "-")) <= maxBigIntDigits
}

// appendBigInt appends the encoding of an integer, its fewest little-endian two's complement bytes.
//
// So 0, and nil, have no bytes.
func appendBigInt(buf []byte, v BigInt) []byte {
	if v == nil || v.Sign() == 0 {
		return buf
	}
	if v.Sign() > 0 {
		buf = appendLittleEndian(buf, v.Bytes())
		if buf[len(buf)-1]&0x80 != 0 {
			buf = append(buf, 0x00)
		}
		return buf
	}
	// the bytes of -v - 1 with each bit flipped, which are the bytes of v
	magnitude := new(big.Int).Neg(v)
	magnitude.Sub(magnitude, big.NewInt(1))
	start := len(buf)
	buf = appendLittleEndian(buf, magnitude.Bytes())
	for i := start; i < len(buf); i++ {
		buf[i] = ^buf[i]
	}
	if len(buf) == start || buf[len(buf)-1]&0x80 == 0 {
		buf = append(buf, 0xFF)
	}
	return buf
}

// appendLittleEndian appends the big-endian bytes in little-endian order.
func appendLittleEndian(buf, bigEndian []byte) []byte {
	start := len(buf)
	buf = append(buf, bigEndian...)
	slices.Reverse(buf[start:])
	return buf
}

// bigIntOf gets the integer of its encoding, which was checked.
func bigIntOf(b []byte) BigInt {
	v := new(big.Int)
	if len(b) == 0 {
		return v
	}
	bigEndian := slices.Clone(b)
	slices.Reverse(bigEndian)
	if bigEndian[0]&0x80 == 0 {
		return v.SetBytes(bigEndian)
	}
	// the bytes with each bit flipped are -v - 1
	for i := range bigEndian {
		bigEndian[i] = ^bigEndian[i]
	}
	v.SetBytes(bigEndian)
	v.Add(v, big.NewInt(1))
	return v.Neg(v)
}
