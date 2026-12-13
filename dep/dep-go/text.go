package protopacket

import (
	"math"
	"strconv"
)

// appendFloat appends the shortest text that reads back as the float of the bit size.
//
// The text is like the text of Rust's serde_json:
//   - A whole number has its fraction. (ex: 1.0)
//   - An exponent is only outside the range of plain digits. (ex: 1e+16)
func appendFloat(text []byte, v float64, bitSize int) []byte {
	if v == 0 {
		return append(text, "0.0"...)
	}
	var scratch [32]byte
	digits := strconv.AppendFloat(scratch[:0], v, 'e', -1, bitSize)
	if digits[0] == '-' {
		text = append(text, '-')
		digits = digits[1:]
	}
	at := 0
	for digits[at] != 'e' {
		at++
	}
	exponent, _ := strconv.Atoi(string(digits[at+1:]))
	mantissa := digits[:at]
	var plain [20]byte
	n := copy(plain[:], mantissa[:1])
	if len(mantissa) > 2 {
		n += copy(plain[n:], mantissa[2:])
	}
	significant := plain[:n]
	low, high := -5, 15
	if bitSize == 32 {
		low, high = -6, 12
	}
	switch {
	case exponent < low || exponent > high:
		text = append(text, significant[0])
		if len(significant) > 1 {
			text = append(text, '.')
			text = append(text, significant[1:]...)
		}
		text = append(text, 'e')
		if exponent >= 0 {
			text = append(text, '+')
		}
		return strconv.AppendInt(text, int64(exponent), 10)
	case exponent < 0:
		text = append(text, "0."...)
		for i := -1; i > exponent; i-- {
			text = append(text, '0')
		}
		return append(text, significant...)
	case len(significant) <= exponent+1:
		text = append(text, significant...)
		for i := len(significant); i <= exponent; i++ {
			text = append(text, '0')
		}
		return append(text, ".0"...)
	default:
		text = append(text, significant[:exponent+1]...)
		text = append(text, '.')
		return append(text, significant[exponent+1:]...)
	}
}

// appendFloatValue appends a float as a JSON number, or as the text of a NaN or an infinity.
func appendFloatValue(text []byte, v float64, bitSize int) []byte {
	switch {
	case math.IsNaN(v):
		return append(text, `"NaN"`...)
	case math.IsInf(v, 1):
		return append(text, `"Infinity"`...)
	case math.IsInf(v, -1):
		return append(text, `"-Infinity"`...)
	default:
		return appendFloat(text, v, bitSize)
	}
}

// appendDate appends the ISO 8601 text of the date.
func appendDate(text []byte, d Date) []byte {
	year, month, day := civilFromDays(int64(d))
	switch {
	case year < 0:
		text = append(text, '-')
		year = -year
	case year > 9999:
		text = append(text, '+')
	}
	text = appendPadded(text, uint64(year), 4)
	text = append(text, '-')
	text = appendPadded(text, uint64(month), 2)
	text = append(text, '-')
	return appendPadded(text, uint64(day), 2)
}

// appendPadded appends the decimal digits of the value, with leading zeros to the width.
func appendPadded(text []byte, v uint64, width int) []byte {
	var digits [20]byte
	n := len(strconv.AppendUint(digits[:0], v, 10))
	for ; n < width; n++ {
		text = append(text, '0')
	}
	return strconv.AppendUint(text, v, 10)
}

// parseDate parses the ISO 8601 text of a date, with a sign only outside the years 0–9999.
func parseDate(text string) (Date, bool) {
	sign := int64(0)
	if len(text) > 0 && (text[0] == '-' || text[0] == '+') {
		sign = 1
		if text[0] == '-' {
			sign = -1
		}
		text = text[1:]
	}
	dash := len(text) - 6
	if dash < 4 || dash > 7 || text[dash] != '-' || text[dash+3] != '-' {
		return 0, false
	}
	digits := text[:dash]
	if len(digits) > 4 && digits[0] == '0' {
		return 0, false
	}
	year, ok := parseDigits(digits)
	month, ok2 := parseDigits(text[dash+1 : dash+3])
	day, ok3 := parseDigits(text[dash+4:])
	if !ok || !ok2 || !ok3 {
		return 0, false
	}
	if sign != 0 {
		year *= sign
	}
	if (sign != 0) == (year >= 0 && year <= 9999) {
		return 0, false
	}
	if month < 1 || month > 12 || day < 1 || day > daysInMonth(year, month) {
		return 0, false
	}
	days := daysFromCivil(year, month, day)
	if days < math.MinInt32 || days > math.MaxInt32 {
		return 0, false
	}
	return Date(days), true
}

// parseDigits parses ASCII decimal digits.
func parseDigits(text string) (int64, bool) {
	if text == "" {
		return 0, false
	}
	v := int64(0)
	for _, c := range []byte(text) {
		if c < '0' || c > '9' {
			return 0, false
		}
		v = v*10 + int64(c-'0')
	}
	return v, true
}

// daysInMonth gets the number of days of the month of the year.
func daysInMonth(year, month int64) int64 {
	switch month {
	case 2:
		if year%4 == 0 && (year%100 != 0 || year%400 == 0) {
			return 29
		}
		return 28
	case 4, 6, 9, 11:
		return 30
	default:
		return 31
	}
}

// floorDiv divides, rounding down.
func floorDiv(a, b int64) int64 {
	q := a / b
	if a%b != 0 && (a < 0) != (b < 0) {
		q--
	}
	return q
}

// daysFromCivil gets the days since 1970-01-01 of a date, with Howard Hinnant's algorithm.
func daysFromCivil(year, month, day int64) int64 {
	if month <= 2 {
		year--
	}
	era := floorDiv(year, 400)
	yearOfEra := year - era*400
	shifted := month + 9
	if month > 2 {
		shifted = month - 3
	}
	dayOfYear := (153*shifted+2)/5 + day - 1
	dayOfEra := yearOfEra*365 + yearOfEra/4 - yearOfEra/100 + dayOfYear
	return era*146_097 + dayOfEra - 719_468
}

// civilFromDays gets the date of the days since 1970-01-01, with Howard Hinnant's algorithm.
func civilFromDays(days int64) (year, month, day int64) {
	days += 719_468
	era := floorDiv(days, 146_097)
	dayOfEra := days - era*146_097
	yearOfEra := (dayOfEra - dayOfEra/1460 + dayOfEra/36_524 - dayOfEra/146_096) / 365
	dayOfYear := dayOfEra - (365*yearOfEra + yearOfEra/4 - yearOfEra/100)
	shifted := (5*dayOfYear + 2) / 153
	day = dayOfYear - (153*shifted+2)/5 + 1
	month = shifted + 3
	if shifted >= 10 {
		month = shifted - 9
	}
	year = yearOfEra + era*400
	if month <= 2 {
		year++
	}
	return year, month, day
}

// appendTimeOfDay appends the ISO 8601 text of the time of day.
func appendTimeOfDay(text []byte, t TimeOfDay) []byte {
	seconds := uint64(t / 1_000_000_000)
	nanos := uint64(t % 1_000_000_000)
	text = appendPadded(text, seconds/3600, 2)
	text = append(text, ':')
	text = appendPadded(text, seconds/60%60, 2)
	text = append(text, ':')
	text = appendPadded(text, seconds%60, 2)
	if nanos == 0 {
		return text
	}
	width := 9
	for nanos%10 == 0 {
		nanos /= 10
		width--
	}
	text = append(text, '.')
	return appendPadded(text, nanos, width)
}

// parseTimeOfDay parses the ISO 8601 text of a time of day.
func parseTimeOfDay(text string) (TimeOfDay, bool) {
	if len(text) < 8 || text[2] != ':' || text[5] != ':' {
		return 0, false
	}
	hour, ok := parseDigits(text[:2])
	minute, ok2 := parseDigits(text[3:5])
	second, ok3 := parseDigits(text[6:8])
	if !ok || !ok2 || !ok3 {
		return 0, false
	}
	nanos := int64(0)
	if len(text) > 8 {
		fraction := text[9:]
		if text[8] != '.' || len(fraction) > 9 {
			return 0, false
		}
		digits, ok := parseDigits(fraction)
		if !ok {
			return 0, false
		}
		nanos = digits
		for i := len(fraction); i < 9; i++ {
			nanos *= 10
		}
	}
	return TimeOfDayOf(int(hour), int(minute), int(second), int(nanos))
}

// base64 alphabet, with the padded form of RFC 4648
const base64Alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"

// appendBase64 appends the padded base-64 text of the bytes.
func appendBase64(text []byte, b []byte) []byte {
	for len(b) >= 3 {
		n := uint32(b[0])<<16 | uint32(b[1])<<8 | uint32(b[2])
		text = append(text, base64Alphabet[n>>18], base64Alphabet[n>>12&63],
			base64Alphabet[n>>6&63], base64Alphabet[n&63])
		b = b[3:]
	}
	switch len(b) {
	case 1:
		n := uint32(b[0]) << 16
		text = append(text, base64Alphabet[n>>18], base64Alphabet[n>>12&63], '=', '=')
	case 2:
		n := uint32(b[0])<<16 | uint32(b[1])<<8
		text = append(text, base64Alphabet[n>>18], base64Alphabet[n>>12&63],
			base64Alphabet[n>>6&63], '=')
	}
	return text
}

// base64DecodedLen gets the decoded byte length of padded base-64 text, or false when the length is invalid.
func base64DecodedLen(text []byte) (int, bool) {
	if len(text)%4 != 0 {
		return 0, false
	}
	if len(text) == 0 {
		return 0, true
	}
	padding := 0
	if text[len(text)-1] == '=' {
		padding++
		if text[len(text)-2] == '=' {
			padding++
		}
	}
	return len(text)/4*3 - padding, true
}

// decodeBase64 decodes padded base-64 text, whose unused bits are 0, into the bytes.
func decodeBase64(b []byte, text []byte) ([]byte, bool) {
	if len(text)%4 != 0 {
		return nil, false
	}
	for at := 0; at < len(text); at += 4 {
		chunk := text[at : at+4]
		padding := 0
		if chunk[3] == '=' {
			padding++
			if chunk[2] == '=' {
				padding++
			}
		}
		if padding > 0 && at+4 != len(text) {
			return nil, false
		}
		n := uint32(0)
		for _, c := range chunk[:4-padding] {
			v := sextet(c)
			if v > 63 {
				return nil, false
			}
			n = n<<6 | uint32(v)
		}
		n <<= 6 * padding
		decoded := [3]byte{byte(n >> 16), byte(n >> 8), byte(n)}
		size := 3 - padding
		for _, c := range decoded[size:] {
			if c != 0 {
				return nil, false
			}
		}
		b = append(b, decoded[:size]...)
	}
	return b, true
}

// sextet gets the value of a base-64 digit, or 255 when it isn't one.
func sextet(c byte) byte {
	switch {
	case c >= 'A' && c <= 'Z':
		return c - 'A'
	case c >= 'a' && c <= 'z':
		return c - 'a' + 26
	case c >= '0' && c <= '9':
		return c - '0' + 52
	case c == '+':
		return 62
	case c == '/':
		return 63
	default:
		return 255
	}
}
