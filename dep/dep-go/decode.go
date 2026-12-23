package protopacket

import (
	"encoding/binary"
	"math"
	"math/bits"
	"unicode/utf8"
)

// CheckLen checks that the bytes are exactly the size.
func CheckLen(b []byte, size int) error {
	if len(b) < size {
		return tooShort(size, len(b))
	}
	if len(b) > size {
		return tooLong(size, len(b))
	}
	return nil
}

// CheckTail checks a struct with a tail, whose header ends with the count of ends at the offset.
//
// The struct is also no longer than a u32 can count.
func CheckTail(b []byte, ends, count int) error {
	if len(b) > math.MaxUint32 {
		return ErrTooLarge
	}
	if len(b) < ends+4*count {
		return tooShort(ends+4*count, len(b))
	}
	return checkEnds(b[ends:], count)
}

// CheckEnds checks an end list at the start of the bytes, for the count of entries after it.
func CheckEnds(b []byte, entries int) error {
	if entries > 1 {
		need := uint64(entries-1) * 4
		if uint64(len(b)) < need {
			return tooShort(int(min(need, uint64(math.MaxInt))), len(b))
		}
	}
	if len(b) > math.MaxUint32 {
		return ErrTooLarge
	}
	return checkEnds(b, entries-1)
}

// checkEnds checks the count of ends at the start of the bytes, which has room for them.
func checkEnds(b []byte, count int) error {
	start := uint64(4 * count)
	for i := 0; i < count; i++ {
		end := uint64(binary.LittleEndian.Uint32(b[4*i:]))
		if end < start || end > uint64(len(b)) {
			return ErrInvalidEnd
		}
		start = end
	}
	return nil
}

// Element gets the value with the index after the end list at the start of the bytes.
//
// The end list was checked, and has the ends of the count of values.
func Element(b []byte, entries, index int) []byte {
	start := 4 * (entries - 1)
	if index > 0 {
		start = int(binary.LittleEndian.Uint32(b[4*(index-1):]))
	}
	if index+1 == entries {
		return b[start:]
	}
	return b[start:binary.LittleEndian.Uint32(b[4*index:])]
}

// ListCount reads the count of a list of variable-size elements that isn't empty.
//
// It also checks the end list after the count.
func ListCount(b []byte) (int, error) {
	if len(b) < 4 {
		return 0, tooShort(4, len(b))
	}
	n := binary.LittleEndian.Uint32(b)
	if n == 0 {
		return 0, ErrInvalidList
	}
	if uint64(n-1)*4 > uint64(len(b)-4) {
		need := min(uint64(n-1)*4, uint64(math.MaxInt))
		return 0, tooShort(int(need), len(b)-4)
	}
	return int(n), CheckEnds(b[4:], int(n))
}

// Slot gets the value with the index of the values of the size that follow each other.
func Slot(b []byte, size, index int) []byte {
	return b[size*index : size*(index+1)]
}

// Optional reads an optional value that isn't an enum or a variant.
//
// A presence byte is first, and then the value or the zeros of the size of an absent value.
// A variable-size value has the size -1, and no bytes when it is absent.
func Optional(b []byte, size int) ([]byte, bool, error) {
	present, err := Presence(b)
	if err != nil {
		return nil, false, err
	}
	if size >= 0 {
		if err := CheckLen(b[1:], size); err != nil {
			return nil, false, err
		}
	}
	if present {
		return b[1:], true, nil
	}
	if size < 0 {
		return nil, false, CheckEmpty(b[1:])
	}
	return nil, false, CheckZeros(b[1:])
}

// PackedCount gets the count of a list of fixed-size elements of the size.
func PackedCount(b []byte, size int) (int, error) {
	if len(b)%size != 0 {
		return 0, ErrInvalidList
	}
	return len(b) / size, nil
}

// MapKeys splits a map that isn't empty into its keys and its values.
func MapKeys(b []byte) (keys, values []byte, err error) {
	if len(b) < 4 {
		return nil, nil, tooShort(4, len(b))
	}
	end := binary.LittleEndian.Uint32(b)
	if end <= 4 || uint64(end) > uint64(len(b)) {
		return nil, nil, ErrInvalidMap
	}
	return b[4:end], b[end:], nil
}

// CheckZeros checks the bytes of an absent value, which are zeros.
func CheckZeros(b []byte) error {
	for _, c := range b {
		if c != 0 {
			return ErrInvalidOptional
		}
	}
	return nil
}

// CheckEmpty checks the bytes of an absent value, which are empty.
func CheckEmpty(b []byte) error {
	if len(b) != 0 {
		return ErrInvalidOptional
	}
	return nil
}

// CheckUnusedBits checks that the bits of the byte from the index on are 0.
func CheckUnusedBits(b byte, used uint8) error {
	if b>>used != 0 {
		return ErrInvalidBitPadding
	}
	return nil
}

// CheckAbsentBit checks that the bit with the index of the byte, of an absent bool, is 0.
func CheckAbsentBit(b byte, index uint8) error {
	if b>>index&1 != 0 {
		return ErrInvalidOptional
	}
	return nil
}

// Presence reads the presence byte of an optional value.
func Presence(b []byte) (bool, error) {
	if len(b) == 0 {
		return false, tooShort(1, 0)
	}
	switch b[0] {
	case 0:
		return false, nil
	case 1:
		return true, nil
	default:
		return false, ErrInvalidOptional
	}
}

// GetBit gets the bit with the index of the byte.
func GetBit(b byte, index uint8) bool {
	return b>>index&1 == 1
}

// DecodeBool reads a bool byte into the target.
func DecodeBool(b []byte, target *bool) error {
	if err := CheckBool(b); err != nil {
		return err
	}
	*target = b[0] == 1
	return nil
}

// CheckBool checks a bool byte, which is 0 or 1.
func CheckBool(b []byte) error {
	if b[0] > 1 {
		return ErrInvalidBool
	}
	return nil
}

// DecodeUint16 reads a u16.
func DecodeUint16(b []byte) uint16 {
	return binary.LittleEndian.Uint16(b)
}

// DecodeUint32 reads a u32.
func DecodeUint32(b []byte) uint32 {
	return binary.LittleEndian.Uint32(b)
}

// DecodeUint64 reads a u64.
func DecodeUint64(b []byte) uint64 {
	return binary.LittleEndian.Uint64(b)
}

// DecodeUint128 reads a u128.
func DecodeUint128(b []byte) Uint128 {
	return Uint128{Hi: binary.LittleEndian.Uint64(b[8:]), Lo: binary.LittleEndian.Uint64(b)}
}

// DecodeInt16 reads an i16.
func DecodeInt16(b []byte) int16 {
	return int16(binary.LittleEndian.Uint16(b))
}

// DecodeInt32 reads an i32.
func DecodeInt32(b []byte) int32 {
	return int32(binary.LittleEndian.Uint32(b))
}

// DecodeInt64 reads an i64.
func DecodeInt64(b []byte) int64 {
	return int64(binary.LittleEndian.Uint64(b))
}

// DecodeInt128 reads an i128.
func DecodeInt128(b []byte) Int128 {
	return Int128{Hi: int64(binary.LittleEndian.Uint64(b[8:])), Lo: binary.LittleEndian.Uint64(b)}
}

// DecodeFloat32 reads an f32 into the target, which is no NaN but the canonical one and not -0.0.
func DecodeFloat32(b []byte, target *float32) error {
	if err := CheckFloat32(b); err != nil {
		return err
	}
	*target = math.Float32frombits(binary.LittleEndian.Uint32(b))
	return nil
}

// CheckFloat32 checks an f32, which is no NaN but the canonical one and not -0.0.
func CheckFloat32(b []byte) error {
	bits := binary.LittleEndian.Uint32(b)
	if v := math.Float32frombits(bits); v != v && bits != nan32 || bits == 1<<31 {
		return ErrInvalidFloat
	}
	return nil
}

// DecodeFloat64 reads an f64 into the target, which is no NaN but the canonical one and not -0.0.
func DecodeFloat64(b []byte, target *float64) error {
	if err := CheckFloat64(b); err != nil {
		return err
	}
	*target = math.Float64frombits(binary.LittleEndian.Uint64(b))
	return nil
}

// CheckFloat64 checks an f64, which is no NaN but the canonical one and not -0.0.
func CheckFloat64(b []byte) error {
	bits := binary.LittleEndian.Uint64(b)
	if v := math.Float64frombits(bits); v != v && bits != nan64 || bits == 1<<63 {
		return ErrInvalidFloat
	}
	return nil
}

// DecodeFloat16 reads an f16 into the target, which is no NaN but the canonical one and not -0.0.
func DecodeFloat16(b []byte, target *Float16) error {
	v, ok := Float16FromBits(binary.LittleEndian.Uint16(b))
	if !ok {
		return ErrInvalidFloat
	}
	*target = v
	return nil
}

// CheckFloat16 checks an f16, which is no NaN but the canonical one and not -0.0.
func CheckFloat16(b []byte) error {
	var v Float16
	return DecodeFloat16(b, &v)
}

// DecodeFloat128 reads an f128 into the target, which is no NaN but the canonical one and not -0.0.
func DecodeFloat128(b []byte, target *Float128) error {
	v, ok := Float128FromBits(DecodeUint128(b))
	if !ok {
		return ErrInvalidFloat
	}
	*target = v
	return nil
}

// CheckFloat128 checks an f128, which is no NaN but the canonical one and not -0.0.
func CheckFloat128(b []byte) error {
	var v Float128
	return DecodeFloat128(b, &v)
}

// DecodeFixed64 reads a fixed<P, S> of at most 18 digits into the target, which has at most P digits.
func DecodeFixed64[P, S Digits](b []byte, target *Fixed64[P, S]) error {
	v, ok := Fixed64Of[P, S](DecodeInt64(b))
	if !ok {
		return ErrInvalidFixed
	}
	*target = v
	return nil
}

// CheckFixed64 checks a fixed<P, S> of at most 18 digits, which has at most the precision of digits.
func CheckFixed64(b []byte, precision int) error {
	if !isFixed64(DecodeInt64(b), precision) {
		return ErrInvalidFixed
	}
	return nil
}

// DecodeFixed128 reads a fixed<P, S> of more than 18 digits into the target, which has at most P digits.
func DecodeFixed128[P, S Digits](b []byte, target *Fixed128[P, S]) error {
	v, ok := Fixed128Of[P, S](DecodeInt128(b))
	if !ok {
		return ErrInvalidFixed
	}
	*target = v
	return nil
}

// CheckFixed128 checks a fixed<P, S> of more than 18 digits, which has at most the precision of digits.
func CheckFixed128(b []byte, precision int) error {
	if !isFixed128(DecodeInt128(b), precision) {
		return ErrInvalidFixed
	}
	return nil
}

// DecodeChar reads a char into the target, which is a Unicode scalar value.
func DecodeChar(b []byte, target *rune) error {
	if err := CheckChar(b); err != nil {
		return err
	}
	*target = rune(binary.LittleEndian.Uint32(b))
	return nil
}

// CheckChar checks a char, which is a Unicode scalar value.
func CheckChar(b []byte) error {
	if v := binary.LittleEndian.Uint32(b); v > utf8.MaxRune || v >= 0xD800 && v <= 0xDFFF {
		return ErrInvalidChar
	}
	return nil
}

// DecodeUUID reads a uuid.
func DecodeUUID(b []byte) UUID {
	return UUID(b[:16])
}

// DecodeString reads a string into the target, which is UTF-8.
func DecodeString(b []byte, target *string) error {
	if err := CheckString(b); err != nil {
		return err
	}
	*target = string(b)
	return nil
}

// CheckString checks a string, which is UTF-8.
func CheckString(b []byte) error {
	if !utf8.Valid(b) {
		return ErrInvalidUTF8
	}
	return nil
}

// DecodeBytes copies the bytes, or gets nil for none.
func DecodeBytes(b []byte) []byte {
	if len(b) == 0 {
		return nil
	}
	return append([]byte(nil), b...)
}

// DecodeBitset reads a bitset into the target.
func DecodeBitset(b []byte, target *Bitset) error {
	if err := CheckBits(b); err != nil {
		return err
	}
	*target = Bitset{encoded: string(b)}
	return nil
}

// DecodeBigInt reads a bigint into the target, which has the fewest bytes of its integer.
func DecodeBigInt(b []byte, target *BigInt) error {
	if err := CheckBigInt(b); err != nil {
		return err
	}
	*target = bigIntOf(b)
	return nil
}

// CheckBigInt checks a bigint, which has the fewest bytes of its integer.
//
// So it has no last byte that only extends the sign of the byte before it, and 0 has no bytes.
func CheckBigInt(b []byte) error {
	n := len(b)
	switch {
	case n == 0:
		return nil
	case n == 1 && b[0] == 0x00,
		n > 1 && b[n-1] == 0x00 && b[n-2]&0x80 == 0,
		n > 1 && b[n-1] == 0xFF && b[n-2]&0x80 != 0:
		return ErrInvalidBigInt
	default:
		return nil
	}
}

// DecodeBitList reads a list of bool values into the target, which is stored like a bitset.
func DecodeBitList(b []byte, target *[]bool) error {
	if err := CheckBits(b); err != nil {
		return err
	}
	*target = bitsOf(b)
	return nil
}

// DecodeBitArray reads an array of the bool values of the target, 8 to a byte.
func DecodeBitArray(b []byte, target []bool) error {
	if err := CheckBitArray(b, len(target)); err != nil {
		return err
	}
	for i := range target {
		target[i] = b[i/8]>>(i%8)&1 == 1
	}
	return nil
}

// CheckBitArray checks an array of the count of bool values, whose last byte is padded with 0 bits.
func CheckBitArray(b []byte, count int) error {
	if count < 0 {
		return ErrInvalidBitPadding
	}
	expected := count / 8
	if count%8 != 0 {
		expected++
	}
	if err := CheckLen(b, expected); err != nil {
		return err
	}
	if used := count % 8; used != 0 && b[len(b)-1]>>used != 0 {
		return ErrInvalidBitPadding
	}
	return nil
}

// CheckBits checks a bitset or a list of bool values, which end with a 1 bit and then 0 bits.
func CheckBits(b []byte) error {
	if len(b) == 0 {
		return nil
	}
	if len(b) > math.MaxInt/8 {
		return ErrTooLarge
	}
	last := b[len(b)-1]
	if last == 0 || len(b) == 1 && last == 1 {
		return ErrInvalidBitPadding
	}
	return nil
}

// DecodeTimeOfDay reads a time of day into the target, which is less than a day.
func DecodeTimeOfDay(b []byte, target *TimeOfDay) error {
	if err := CheckTimeOfDay(b); err != nil {
		return err
	}
	*target = TimeOfDay(binary.LittleEndian.Uint64(b))
	return nil
}

// CheckTimeOfDay checks a time of day, which is less than a day.
func CheckTimeOfDay(b []byte) error {
	if TimeOfDay(binary.LittleEndian.Uint64(b)) >= Day {
		return ErrInvalidTimeOfDay
	}
	return nil
}

// DecodeEnum reads the tag of an enum into the target, which isn't 0.
func DecodeEnum(b []byte, target *uint16) error {
	if err := CheckEnum(b); err != nil {
		return err
	}
	*target = binary.LittleEndian.Uint16(b)
	return nil
}

// CheckEnum checks the tag of an enum, which isn't 0.
func CheckEnum(b []byte) error {
	if binary.LittleEndian.Uint16(b) == 0 {
		return ErrInvalidEnum
	}
	return nil
}

// DecodeCase reads the tag of a variant, which isn't 0, and gets the bytes of its case.
func DecodeCase(b []byte, levels int) (uint16, []byte, error) {
	if levels <= 0 {
		return 0, nil, ErrNestedTooDeep
	}
	if len(b) < 2 {
		return 0, nil, tooShort(2, len(b))
	}
	if len(b) > math.MaxUint32 {
		return 0, nil, ErrTooLarge
	}
	tag := binary.LittleEndian.Uint16(b)
	if tag == 0 {
		return 0, nil, ErrInvalidVariant
	}
	return tag, b[2:], nil
}

// CheckLevels checks that a struct or a message has a level left.
func CheckLevels(levels int) error {
	if levels <= 0 {
		return ErrNestedTooDeep
	}
	return nil
}

// bitsOf gets the bits of the encoding of a bitset, which was checked, or nil for none.
func bitsOf(b []byte) []bool {
	if len(b) == 0 {
		return nil
	}
	count := 8*(len(b)-1) + 7 - bits.LeadingZeros8(b[len(b)-1])
	v := make([]bool, count)
	for i := range v {
		v[i] = b[i/8]>>(i%8)&1 == 1
	}
	return v
}
