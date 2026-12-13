package protopacket

import (
	"encoding/binary"
	"iter"
	"math/bits"
	"sort"
)

// The sizes of elements that aren't a number of bytes, for the views & the builders.
const (
	// SizeVariable is the size of a variable-size element, which has an end.
	SizeVariable = -1

	// SizeBit is the size of a bool element, which is a bit.
	SizeBit = -2
)

// the bytes of a bool, for a reader of an element that is a bit
var bitBytes = [2]byte{0, 1}

// ListRef is a read-only view of an encoded list or array, which reads an element when it is got.
type ListRef[T any] struct {
	b    []byte
	n    int
	size int
	read func(b []byte) T
}

// NewListRef creates the view of an encoded list that was checked, with the reader of its elements.
//
// The size is the size of an element, or SizeVariable or SizeBit.
// A list of elements of no size is stored like a list of variable-size elements.
func NewListRef[T any](b []byte, size int, read func(b []byte) T) ListRef[T] {
	l := ListRef[T]{b: b, size: size, read: read}
	switch {
	case len(b) == 0:
	case size == SizeBit:
		l.n = 8*len(b) - bits.LeadingZeros8(b[len(b)-1]) - 1
	case size > 0:
		l.n = len(b) / size
	default:
		l.n = int(binary.LittleEndian.Uint32(b))
		l.b = b[4:]
		l.size = SizeVariable
	}
	return l
}

// NewArrayRef creates the view of an encoded array of the count of elements that was checked.
//
// The size is the size of an element, or SizeVariable or SizeBit.
func NewArrayRef[T any](b []byte, count, size int, read func(b []byte) T) ListRef[T] {
	return ListRef[T]{b: b, n: count, size: size, read: read}
}

// Len gets the number of elements.
func (l ListRef[T]) Len() int {
	return l.n
}

// At gets the element at the index, which must be less than Len.
func (l ListRef[T]) At(index int) T {
	if index < 0 || index >= l.n {
		panic("protopacket: list index out of range")
	}
	return l.read(l.bytesAt(index))
}

// bytesAt gets the encoding of the element at the index, where a bit is a bool byte.
func (l ListRef[T]) bytesAt(index int) []byte {
	switch {
	case l.size == SizeBit:
		bit := l.b[index/8] >> (index % 8) & 1
		return bitBytes[bit : bit+1 : bit+1]
	case l.size >= 0:
		return Slot(l.b, l.size, index)
	default:
		return Element(l.b, l.n, index)
	}
}

// All gets the indexes & the elements, in order.
func (l ListRef[T]) All() iter.Seq2[int, T] {
	return func(yield func(int, T) bool) {
		for i := range l.n {
			if !yield(i, l.At(i)) {
				return
			}
		}
	}
}

// SetRef is a read-only view of an encoded set, whose elements are in increasing order.
type SetRef[T any] struct {
	list    ListRef[T]
	compare func(a, b T) int
}

// NewSetRef creates the view of an encoded set that was checked, with the reader of its elements.
//
// The size is like the size of a list, & the elements are compared in the order of the format.
func NewSetRef[T any](b []byte, size int, read func(b []byte) T, compare func(a, b T) int) SetRef[T] {
	return SetRef[T]{list: NewListRef(b, size, read), compare: compare}
}

// Len gets the number of elements.
func (s SetRef[T]) Len() int {
	return s.list.n
}

// At gets the element at the index, which must be less than Len.
func (s SetRef[T]) At(index int) T {
	return s.list.At(index)
}

// All gets the indexes & the elements, in order.
func (s SetRef[T]) All() iter.Seq2[int, T] {
	return s.list.All()
}

// Contains checks if the set has the element, with a binary search.
func (s SetRef[T]) Contains(element T) bool {
	_, ok := search(s.list, element, s.compare)
	return ok
}

// MapRef is a read-only view of an encoded map, whose keys are in increasing order.
type MapRef[K, V any] struct {
	keys    ListRef[K]
	values  ListRef[V]
	compare func(a, b K) int
}

// NewMapRef creates the view of an encoded map that was checked, with the readers of its entries.
//
// The sizes are like the size of a list, & the keys are compared in the order of the format.
func NewMapRef[K, V any](
	b []byte,
	keySize, valueSize int,
	key func(b []byte) K,
	value func(b []byte) V,
	compare func(a, b K) int,
) MapRef[K, V] {
	if len(b) == 0 {
		return MapRef[K, V]{
			keys:    ListRef[K]{size: keySize, read: key},
			values:  ListRef[V]{size: valueSize, read: value},
			compare: compare,
		}
	}
	end := binary.LittleEndian.Uint32(b)
	keys := NewListRef(b[4:end], keySize, key)
	values := NewArrayRef(b[end:], keys.n, valueSize, value)
	return MapRef[K, V]{keys: keys, values: values, compare: compare}
}

// Len gets the number of entries.
func (m MapRef[K, V]) Len() int {
	return m.keys.n
}

// Key gets the key of the entry at the index, which must be less than Len.
func (m MapRef[K, V]) Key(index int) K {
	return m.keys.At(index)
}

// Value gets the value of the entry at the index, which must be less than Len.
func (m MapRef[K, V]) Value(index int) V {
	return m.values.At(index)
}

// All gets the keys & the values, in key order.
func (m MapRef[K, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for i := range m.keys.n {
			if !yield(m.keys.At(i), m.values.At(i)) {
				return
			}
		}
	}
}

// Get gets the value of the key, with a binary search, & whether the map has the key.
func (m MapRef[K, V]) Get(key K) (V, bool) {
	if index, ok := search(m.keys, key, m.compare); ok {
		return m.values.At(index), true
	}
	var zero V
	return zero, false
}

// search gets the index of the element of the list in increasing order, & whether it has it.
func search[T any](l ListRef[T], element T, compare func(a, b T) int) (int, bool) {
	index := sort.Search(l.n, func(i int) bool {
		return compare(l.At(i), element) >= 0
	})
	return index, index < l.n && compare(l.At(index), element) == 0
}
