package protopacket

import (
	"slices"
	"strconv"
)

// Grow appends a zero value to the slice, and gets a pointer to it.
func Grow[T any](s *[]T) *T {
	var zero T
	*s = append(*s, zero)
	return &(*s)[len(*s)-1]
}

// OrZero gets the pointer, or a pointer to a zero value when it is nil.
func OrZero[T any](p *T) *T {
	if p == nil {
		return new(T)
	}
	return p
}

// StrictlyIncreasing checks if the elements are in increasing order and not equal.
func StrictlyIncreasing[T any](s []T, compare func(T, T) int) bool {
	for i := 1; i < len(s); i++ {
		if compare(s[i-1], s[i]) >= 0 {
			return false
		}
	}
	return true
}

// StrictlyIncreasingKeys checks if the keys of the entries are in increasing order and not equal.
func StrictlyIncreasingKeys[K, V any](entries []Entry[K, V], compare func(K, K) int) bool {
	return isStrictlyIncreasing(entries, compare)
}

// SortUnique sorts the elements, and checks that no two are equal.
func SortUnique[T any](s []T, compare func(T, T) int) bool {
	slices.SortFunc(s, compare)
	return StrictlyIncreasing(s, compare)
}

// SortUniqueKeys sorts the entries by their keys, and checks that no two keys are equal.
func SortUniqueKeys[K, V any](entries []Entry[K, V], compare func(K, K) int) bool {
	slices.SortFunc(entries, func(a, b Entry[K, V]) int {
		return compare(a.Key, b.Key)
	})
	return isStrictlyIncreasing(entries, compare)
}

// FormatTag gets the text of a tag number.
func FormatTag(tag uint16) string {
	return strconv.FormatUint(uint64(tag), 10)
}

// ParseTag parses the text of a tag number: 1 to 65535, in digits with no leading zero.
func ParseTag[T string | []byte](text T) (uint16, bool) {
	if len(text) == 0 || len(text) > 5 || text[0] == '0' {
		return 0, false
	}
	v := 0
	for i := 0; i < len(text); i++ {
		c := text[i]
		if c < '0' || c > '9' {
			return 0, false
		}
		v = v*10 + int(c-'0')
	}
	return uint16(v), v <= 0xFFFF
}
