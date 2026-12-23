package protopacket

import (
	"bytes"
	"cmp"
	"slices"
)

// Compare compares two integers, strings or other ordered values that aren't floats.
func Compare[T cmp.Ordered](a, b T) int {
	return cmp.Compare(a, b)
}

// compareOrdered compares two ordered values.
func compareOrdered[T cmp.Ordered](a, b T) int {
	return cmp.Compare(a, b)
}

// CompareBool compares two bools, with false first.
func CompareBool(a, b bool) int {
	switch {
	case a == b:
		return 0
	case b:
		return -1
	default:
		return 1
	}
}

// CompareFloat compares two floats, with NaN last and -0.0 equal to 0.0.
func CompareFloat[T float32 | float64](a, b T) int {
	switch {
	case a < b:
		return -1
	case a > b:
		return 1
	case a == b:
		return 0
	case a != a && b != b:
		return 0
	case a != a:
		return 1
	default:
		return -1
	}
}

// CompareBytes compares the bytes.
func CompareBytes(a, b []byte) int {
	return bytes.Compare(a, b)
}

// CompareUUID compares the bytes of two uuids.
func CompareUUID(a, b UUID) int {
	return bytes.Compare(a[:], b[:])
}

// CompareSlices compares the elements, with a prefix first.
func CompareSlices[T any](a, b []T, compare func(T, T) int) int {
	for i := 0; i < len(a) && i < len(b); i++ {
		if c := compare(a[i], b[i]); c != 0 {
			return c
		}
	}
	return cmp.Compare(len(a), len(b))
}

// CompareOptions compares two optional values, with an absent value first.
func CompareOptions[T any](a, b Option[T], compare func(T, T) int) int {
	switch {
	case a.Valid && b.Valid:
		return compare(a.Value, b.Value)
	default:
		return CompareBool(a.Valid, b.Valid)
	}
}

// ComparePointers compares two values in boxes, where nil is the zero value.
func ComparePointers[T any](a, b *T, compare func(*T, *T) int) int {
	var zero T
	if a == nil {
		a = &zero
	}
	if b == nil {
		b = &zero
	}
	return compare(a, b)
}

// CompareOptionalPointers compares two optional values in boxes, where nil is absent and first.
func CompareOptionalPointers[T any](a, b *T, compare func(*T, *T) int) int {
	switch {
	case a != nil && b != nil:
		return compare(a, b)
	default:
		return CompareBool(a != nil, b != nil)
	}
}

// CompareMaps compares the entries of two maps in key order, with a prefix first.
func CompareMaps[K comparable, V any](a, b map[K]V, key func(K, K) int, value func(V, V) int) int {
	x, _ := SortedEntries(a, key)
	y, _ := SortedEntries(b, key)
	return compareEntries(x, y, key, value)
}

// CompareEntries compares the entries of two maps in key order, with a prefix first.
func CompareEntries[K, V any](a, b []Entry[K, V], key func(K, K) int, value func(V, V) int) int {
	x, _ := SortEntries(a, key)
	y, _ := SortEntries(b, key)
	return compareEntries(x, y, key, value)
}

// compareEntries compares the entries of two maps, which are in key order.
func compareEntries[K, V any](a, b []Entry[K, V], key func(K, K) int, value func(V, V) int) int {
	return CompareSlices(a, b, func(x, y Entry[K, V]) int {
		if c := key(x.Key, y.Key); c != 0 {
			return c
		}
		return value(x.Value, y.Value)
	})
}

// CompareEncoded compares the encodings of two messages or variants.
//
// A value that can't be encoded sorts before any value that can.
func CompareEncoded(a, b Encodable) int {
	ab, aOK := encodeForCompare(a)
	bb, bOK := encodeForCompare(b)
	if aOK != bOK {
		return CompareBool(aOK, bOK)
	}
	return bytes.Compare(ab, bb)
}

// encodeForCompare encodes the value and reports whether encoding succeeded.
func encodeForCompare(v Encodable) ([]byte, bool) {
	if v == nil {
		return nil, false
	}
	e := NewEncoder(nil)
	v.EncodePacket(&e)
	encoded, err := e.Finish(nil)
	if err != nil {
		return nil, false
	}
	return encoded, true
}

// Order gets the indexes of the n elements in increasing order, or nil when they already are.
//
// It fails when two elements are equal.
func Order(n int, compare func(i, j int) int) ([]int, bool) {
	sorted := true
	for i := 1; i < n; i++ {
		if c := compare(i-1, i); c >= 0 {
			if c == 0 {
				return nil, false
			}
			sorted = false
			break
		}
	}
	if sorted {
		return nil, true
	}
	order := make([]int, n)
	for i := range order {
		order[i] = i
	}
	slices.SortFunc(order, compare)
	for i := 1; i < n; i++ {
		if compare(order[i-1], order[i]) == 0 {
			return nil, false
		}
	}
	return order, true
}

// At gets the index of the element at the position of the order, which is nil when it is in order.
func At(order []int, position int) int {
	if order == nil {
		return position
	}
	return order[position]
}

// SortedEntries gets the entries of the map in key order.
//
// It fails when two keys are equal in the format but not in Go, which only NaN keys are.
func SortedEntries[K comparable, V any](m map[K]V, compare func(K, K) int) ([]Entry[K, V], bool) {
	entries := make([]Entry[K, V], 0, len(m))
	for k, v := range m {
		entries = append(entries, Entry[K, V]{Key: k, Value: v})
	}
	slices.SortFunc(entries, func(a, b Entry[K, V]) int {
		return compare(a.Key, b.Key)
	})
	return entries, isStrictlyIncreasing(entries, compare)
}

// SortEntries gets the entries in key order, which are the entries when they already are.
//
// It fails when two keys are equal.
func SortEntries[K, V any](entries []Entry[K, V], compare func(K, K) int) ([]Entry[K, V], bool) {
	if isStrictlyIncreasing(entries, compare) {
		return entries, true
	}
	entries = slices.Clone(entries)
	slices.SortStableFunc(entries, func(a, b Entry[K, V]) int {
		return compare(a.Key, b.Key)
	})
	return entries, isStrictlyIncreasing(entries, compare)
}

// isStrictlyIncreasing checks if the keys of the entries are in increasing order and not equal.
func isStrictlyIncreasing[K, V any](entries []Entry[K, V], compare func(K, K) int) bool {
	for i := 1; i < len(entries); i++ {
		if compare(entries[i-1].Key, entries[i].Key) >= 0 {
			return false
		}
	}
	return true
}
