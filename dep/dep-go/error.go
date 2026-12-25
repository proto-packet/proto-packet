package protopacket

import "strconv"

// ErrorKind is the reason a value can't be encoded or decoded.
type ErrorKind uint8

const (
	// KindTooShort is a value whose bytes end too soon.
	KindTooShort ErrorKind = iota + 1

	// KindTooLong is a value with bytes after its end.
	KindTooLong

	// KindTooLarge is a value whose size or count can't be stored, or a bigint too long for JSON.
	KindTooLarge

	// KindInvalidBitPadding is a bit that isn't used and isn't 0.
	KindInvalidBitPadding

	// KindInvalidEnd is an end before the start of its value or past the end of the bytes.
	KindInvalidEnd

	// KindInvalidUTF8 is a string that isn't UTF-8.
	KindInvalidUTF8

	// KindInvalidChar is a char that isn't a Unicode scalar value.
	KindInvalidChar

	// KindInvalidFloat is a NaN that isn't the canonical one, or a negative zero.
	KindInvalidFloat

	// KindInvalidTimeOfDay is a time of day of a day or more.
	KindInvalidTimeOfDay

	// KindInvalidOptional is a presence that isn't 0 or 1, or an absent value that isn't empty.
	KindInvalidOptional

	// KindInvalidBool is a bool byte that isn't 0 or 1.
	KindInvalidBool

	// KindInvalidList is a list with a count that doesn't match its bytes.
	KindInvalidList

	// KindInvalidMap is a map with keys out of order, or that can't be split into keys and values.
	KindInvalidMap

	// KindInvalidSet is a set with elements out of order.
	KindInvalidSet

	// KindInvalidMessage is a message with no fields, or with tags out of order.
	KindInvalidMessage

	// KindInvalidEnum is an enum with the tag 0.
	KindInvalidEnum

	// KindInvalidVariant is a variant with the tag 0, or with no case.
	KindInvalidVariant

	// KindNestedTooDeep is a value nested more than MaxLevels deep.
	KindNestedTooDeep

	// KindInvalidFixed is a fixed<P, S> with more than P digits.
	KindInvalidFixed

	// KindInvalidBigInt is a bigint with more bytes than the fewest bytes of its integer.
	KindInvalidBigInt

	// KindIndexOutOfRange is an index past the last element of a list or an array, or of an absent array.
	KindIndexOutOfRange
)

// Error is why a value can't be encoded or decoded.
type Error struct {
	// Kind is the reason.
	Kind ErrorKind

	// Expected is the number of bytes needed, for a value that is too short or too long.
	Expected int

	// Actual is the number of bytes there are, for a value that is too short or too long.
	Actual int
}

// The errors of each kind, to compare with errors.Is.
var (
	ErrTooShort          error = &Error{Kind: KindTooShort}
	ErrTooLong           error = &Error{Kind: KindTooLong}
	ErrTooLarge          error = &Error{Kind: KindTooLarge}
	ErrInvalidBitPadding error = &Error{Kind: KindInvalidBitPadding}
	ErrInvalidEnd        error = &Error{Kind: KindInvalidEnd}
	ErrInvalidUTF8       error = &Error{Kind: KindInvalidUTF8}
	ErrInvalidChar       error = &Error{Kind: KindInvalidChar}
	ErrInvalidFloat      error = &Error{Kind: KindInvalidFloat}
	ErrInvalidTimeOfDay  error = &Error{Kind: KindInvalidTimeOfDay}
	ErrInvalidOptional   error = &Error{Kind: KindInvalidOptional}
	ErrInvalidBool       error = &Error{Kind: KindInvalidBool}
	ErrInvalidList       error = &Error{Kind: KindInvalidList}
	ErrInvalidMap        error = &Error{Kind: KindInvalidMap}
	ErrInvalidSet        error = &Error{Kind: KindInvalidSet}
	ErrInvalidMessage    error = &Error{Kind: KindInvalidMessage}
	ErrInvalidEnum       error = &Error{Kind: KindInvalidEnum}
	ErrInvalidVariant    error = &Error{Kind: KindInvalidVariant}
	ErrNestedTooDeep     error = &Error{Kind: KindNestedTooDeep}
	ErrInvalidFixed      error = &Error{Kind: KindInvalidFixed}
	ErrInvalidBigInt     error = &Error{Kind: KindInvalidBigInt}
	ErrIndexOutOfRange   error = &Error{Kind: KindIndexOutOfRange}
)

// Error gets the text of the error.
func (e *Error) Error() string {
	switch e.Kind {
	case KindTooShort:
		return "expected at least " + strconv.Itoa(e.Expected) + " bytes, got " +
			strconv.Itoa(e.Actual)
	case KindTooLong:
		return "expected " + strconv.Itoa(e.Expected) + " bytes, got " + strconv.Itoa(e.Actual)
	case KindTooLarge:
		return "too large"
	case KindInvalidBitPadding:
		return "invalid bit padding"
	case KindInvalidEnd:
		return "invalid end"
	case KindInvalidUTF8:
		return "invalid UTF-8"
	case KindInvalidChar:
		return "invalid char"
	case KindInvalidFloat:
		return "invalid float"
	case KindInvalidTimeOfDay:
		return "invalid time of day"
	case KindInvalidOptional:
		return "invalid optional"
	case KindInvalidBool:
		return "invalid bool"
	case KindInvalidList:
		return "invalid list"
	case KindInvalidMap:
		return "invalid map"
	case KindInvalidSet:
		return "invalid set"
	case KindInvalidMessage:
		return "invalid message"
	case KindInvalidEnum:
		return "invalid enum"
	case KindInvalidVariant:
		return "invalid variant"
	case KindNestedTooDeep:
		return "too many nested levels"
	case KindInvalidFixed:
		return "invalid fixed"
	case KindInvalidBigInt:
		return "invalid bigint"
	case KindIndexOutOfRange:
		return "the index is past the last element"
	default:
		return "unknown error"
	}
}

// Is checks if the target is an *Error of the same kind, so errors.Is ignores the byte counts.
func (e *Error) Is(target error) bool {
	other, ok := target.(*Error)
	return ok && other.Kind == e.Kind
}

// tooShort creates the error of a value that needs the expected bytes and has the actual bytes.
func tooShort(expected, actual int) error {
	return &Error{Kind: KindTooShort, Expected: expected, Actual: actual}
}

// tooLong creates the error of a value that needs the expected bytes and has the actual bytes.
func tooLong(expected, actual int) error {
	return &Error{Kind: KindTooLong, Expected: expected, Actual: actual}
}

// wrongLen creates the error of a value that needs the expected bytes and has the actual bytes.
//
// Inlining it would put its code in every decoded field.
//
//go:noinline
func wrongLen(expected, actual int) error {
	if actual < expected {
		return tooShort(expected, actual)
	}
	return tooLong(expected, actual)
}

// JSONError is why JSON text can't be read.
//
// A value that can't be written as JSON fails with the *Error of its encoding.
type JSONError struct {
	// Offset is the byte offset in the text where reading failed.
	Offset int

	// Reason is the reason.
	Reason string
}

// Error gets the text of the error.
func (e *JSONError) Error() string {
	return "JSON at " + strconv.Itoa(e.Offset) + ": " + e.Reason
}
