package protopacket

import (
	"encoding/binary"
	"iter"
	"math/bits"
	"sort"
)

// The sizes of elements that aren't a number of bytes, for the views and the builders.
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

// All gets the indexes and the elements, in order.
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
// The size is like the size of a list, and the elements are compared in the order of the format.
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

// All gets the indexes and the elements, in order.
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
// The sizes are like the size of a list, and the keys are compared in the order of the format.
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

// All gets the keys and the values, in key order.
func (m MapRef[K, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for i := range m.keys.n {
			if !yield(m.keys.At(i), m.values.At(i)) {
				return
			}
		}
	}
}

// Get gets the value of the key, with a binary search, and whether the map has the key.
func (m MapRef[K, V]) Get(key K) (V, bool) {
	if index, ok := search(m.keys, key, m.compare); ok {
		return m.values.At(index), true
	}
	var zero V
	return zero, false
}

// search gets the index of the element of the list in increasing order, and whether it has it.
func search[T any](l ListRef[T], element T, compare func(a, b T) int) (int, bool) {
	index := sort.Search(l.n, func(i int) bool {
		return compare(l.At(i), element) >= 0
	})
	return index, index < l.n && compare(l.At(index), element) == 0
}

// ListView is a read-only view of a list or array of elements.
type ListView[T any] interface {
	// Len gets the number of elements.
	Len() int

	// At gets the element at the index, which must be less than Len.
	At(index int) T

	// All gets the indexes and the elements, in order.
	All() iter.Seq2[int, T]
}

// sliceListView views a native slice as a ListView.
type sliceListView[T any] struct {
	s []T
}

// SliceListView creates a read-only view of the slice.
func SliceListView[T any](s []T) ListView[T] {
	return sliceListView[T]{s: s}
}

func (l sliceListView[T]) Len() int {
	return len(l.s)
}

func (l sliceListView[T]) At(index int) T {
	if index < 0 || index >= len(l.s) {
		panic("protopacket: list index out of range")
	}
	return l.s[index]
}

func (l sliceListView[T]) All() iter.Seq2[int, T] {
	return func(yield func(int, T) bool) {
		for i, v := range l.s {
			if !yield(i, v) {
				return
			}
		}
	}
}

// mappedListView maps the elements of a ListView with a function.
type mappedListView[S, T any] struct {
	list ListView[S]
	fn   func(S) T
}

// MappedListView creates a read-only view of list with each element mapped by fn.
func MappedListView[S, T any](list ListView[S], fn func(S) T) ListView[T] {
	return mappedListView[S, T]{list: list, fn: fn}
}

func (l mappedListView[S, T]) Len() int {
	return l.list.Len()
}

func (l mappedListView[S, T]) At(index int) T {
	return l.fn(l.list.At(index))
}

func (l mappedListView[S, T]) All() iter.Seq2[int, T] {
	return func(yield func(int, T) bool) {
		for i, v := range l.list.All() {
			if !yield(i, l.fn(v)) {
				return
			}
		}
	}
}

// mappedSliceView maps the elements of a native slice with a function.
type mappedSliceView[S, T any] struct {
	s  []S
	fn func(S) T
}

// MappedSliceView creates a read-only view of s with each element mapped by fn.
func MappedSliceView[S, T any](s []S, fn func(S) T) ListView[T] {
	return mappedSliceView[S, T]{s: s, fn: fn}
}

func (l mappedSliceView[S, T]) Len() int {
	return len(l.s)
}

func (l mappedSliceView[S, T]) At(index int) T {
	if index < 0 || index >= len(l.s) {
		panic("protopacket: list index out of range")
	}
	return l.fn(l.s[index])
}

func (l mappedSliceView[S, T]) All() iter.Seq2[int, T] {
	return func(yield func(int, T) bool) {
		for i, v := range l.s {
			if !yield(i, l.fn(v)) {
				return
			}
		}
	}
}

// SetView is a read-only view of a set of elements.
type SetView[T any] interface {
	// Len gets the number of elements.
	Len() int

	// At gets the element at the index, which must be less than Len.
	At(index int) T

	// All gets the indexes and the elements.
	All() iter.Seq2[int, T]

	// Contains checks if the set has the element.
	Contains(element T) bool
}

// sliceSetView views a native set slice as a SetView.
type sliceSetView[T any] struct {
	s       []T
	compare func(a, b T) int
}

// SliceSetView creates a read-only view of a native set slice using compare for membership checks.
func SliceSetView[T any](s []T, compare func(a, b T) int) SetView[T] {
	return sliceSetView[T]{s: s, compare: compare}
}

func (s sliceSetView[T]) Len() int {
	return len(s.s)
}

func (s sliceSetView[T]) At(index int) T {
	if index < 0 || index >= len(s.s) {
		panic("protopacket: list index out of range")
	}
	return s.s[index]
}

func (s sliceSetView[T]) All() iter.Seq2[int, T] {
	return func(yield func(int, T) bool) {
		for i, v := range s.s {
			if !yield(i, v) {
				return
			}
		}
	}
}

func (s sliceSetView[T]) Contains(element T) bool {
	for _, v := range s.s {
		if s.compare(v, element) == 0 {
			return true
		}
	}
	return false
}

// MapView is a read-only view of a map of keys and values.
type MapView[K, V any] interface {
	// Len gets the number of entries.
	Len() int

	// All gets the keys and the values.
	All() iter.Seq2[K, V]

	// Get gets the value of the key and whether the map has the key.
	Get(key K) (V, bool)
}

// goMapView views a native Go map as a MapView.
type goMapView[K comparable, V any] struct {
	m map[K]V
}

// GoMapView creates a read-only view of a native Go map.
func GoMapView[K comparable, V any](m map[K]V) MapView[K, V] {
	return goMapView[K, V]{m: m}
}

func (m goMapView[K, V]) Len() int {
	return len(m.m)
}

func (m goMapView[K, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for k, v := range m.m {
			if !yield(k, v) {
				return
			}
		}
	}
}

func (m goMapView[K, V]) Get(key K) (V, bool) {
	v, ok := m.m[key]
	return v, ok
}

// mappedGoMapView views a native Go map with values mapped by a function.
type mappedGoMapView[K comparable, S, V any] struct {
	m  map[K]S
	fn func(S) V
}

// MappedGoMapView creates a read-only view of a native Go map with values mapped by fn.
func MappedGoMapView[K comparable, S, V any](m map[K]S, fn func(S) V) MapView[K, V] {
	return mappedGoMapView[K, S, V]{m: m, fn: fn}
}

func (m mappedGoMapView[K, S, V]) Len() int {
	return len(m.m)
}

func (m mappedGoMapView[K, S, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for k, v := range m.m {
			if !yield(k, m.fn(v)) {
				return
			}
		}
	}
}

func (m mappedGoMapView[K, S, V]) Get(key K) (V, bool) {
	if v, ok := m.m[key]; ok {
		return m.fn(v), true
	}
	var zero V
	return zero, false
}

// entriesMapView views a slice of map entries as a MapView.
type entriesMapView[K, V any] struct {
	entries []Entry[K, V]
	compare func(a, b K) int
}

// EntriesMapView creates a read-only view of a slice of map entries.
func EntriesMapView[K, V any](entries []Entry[K, V], compare func(a, b K) int) MapView[K, V] {
	return entriesMapView[K, V]{entries: entries, compare: compare}
}

func (m entriesMapView[K, V]) Len() int {
	return len(m.entries)
}

func (m entriesMapView[K, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for _, entry := range m.entries {
			if !yield(entry.Key, entry.Value) {
				return
			}
		}
	}
}

func (m entriesMapView[K, V]) Get(key K) (V, bool) {
	for _, entry := range m.entries {
		if m.compare(entry.Key, key) == 0 {
			return entry.Value, true
		}
	}
	var zero V
	return zero, false
}

// mappedEntriesMapView views a slice of map entries with values mapped by a function.
type mappedEntriesMapView[K, S, V any] struct {
	entries []Entry[K, S]
	compare func(a, b K) int
	fn      func(S) V
}

// MappedEntriesMapView creates a read-only view of a slice of map entries with values mapped by fn.
func MappedEntriesMapView[K, S, V any](
	entries []Entry[K, S],
	compare func(a, b K) int,
	fn func(S) V,
) MapView[K, V] {
	return mappedEntriesMapView[K, S, V]{entries: entries, compare: compare, fn: fn}
}

func (m mappedEntriesMapView[K, S, V]) Len() int {
	return len(m.entries)
}

func (m mappedEntriesMapView[K, S, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for _, entry := range m.entries {
			if !yield(entry.Key, m.fn(entry.Value)) {
				return
			}
		}
	}
}

func (m mappedEntriesMapView[K, S, V]) Get(key K) (V, bool) {
	for _, entry := range m.entries {
		if m.compare(entry.Key, key) == 0 {
			return m.fn(entry.Value), true
		}
	}
	var zero V
	return zero, false
}

// mappedMapView maps the values of a MapView with a function.
type mappedMapView[K, S, V any] struct {
	m  MapView[K, S]
	fn func(S) V
}

// MappedMapView creates a read-only view of m with each value mapped by fn.
func MappedMapView[K, S, V any](m MapView[K, S], fn func(S) V) MapView[K, V] {
	return mappedMapView[K, S, V]{m: m, fn: fn}
}

func (m mappedMapView[K, S, V]) Len() int {
	return m.m.Len()
}

func (m mappedMapView[K, S, V]) All() iter.Seq2[K, V] {
	return func(yield func(K, V) bool) {
		for k, v := range m.m.All() {
			if !yield(k, m.fn(v)) {
				return
			}
		}
	}
}

func (m mappedMapView[K, S, V]) Get(key K) (V, bool) {
	if v, ok := m.m.Get(key); ok {
		return m.fn(v), true
	}
	var zero V
	return zero, false
}

// OptionFromPointer converts a pointer to an Option.
func OptionFromPointer[T any](p *T) Option[T] {
	if p == nil {
		return None[T]()
	}
	return Some(*p)
}

// MapOptionPointer converts a pointer to a mapped Option.
func MapOptionPointer[S, T any](p *S, fn func(S) T) Option[T] {
	if p == nil {
		return None[T]()
	}
	return Some(fn(*p))
}
