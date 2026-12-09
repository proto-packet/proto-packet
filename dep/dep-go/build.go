package protopacket

// Elements are the elements of a list or a set of a builder, which are got when it is encoded.
type Elements[T any] interface {
	// Len gets the number of elements.
	Len() int

	// At gets the element at the index, which is less than Len.
	At(index int) T
}

// Entries are the entries of a map of a builder, which are got when it is encoded.
type Entries[K, V any] interface {
	// Len gets the number of entries.
	Len() int

	// Key gets the key of the entry at the index, which is less than Len.
	Key(index int) K

	// Value gets the value of the entry at the index, which is less than Len.
	Value(index int) V
}

// Slice is a slice as the elements of a builder.
type Slice[T any] []T

// Len gets the number of elements.
func (s Slice[T]) Len() int {
	return len(s)
}

// At gets the element at the index.
func (s Slice[T]) At(index int) T {
	return s[index]
}

// MapList gets the elements of the slice, each mapped by the fn when it is got.
func MapList[E, T any](s []E, f func(E) T) Elements[T] {
	return mappedList[E, T]{s: s, f: f}
}

// mappedList is the elements of a slice, each mapped by a fn when it is got.
type mappedList[E, T any] struct {
	s []E
	f func(E) T
}

// Len gets the number of elements.
func (l mappedList[E, T]) Len() int {
	return len(l.s)
}

// At gets the element at the index, mapped.
func (l mappedList[E, T]) At(index int) T {
	return l.f(l.s[index])
}

// EntrySlice is a slice of entries as the entries of a builder, in any order.
type EntrySlice[K, V any] []Entry[K, V]

// EntriesOf gets the entries of the map, in any order.
func EntriesOf[K comparable, V any](m map[K]V) EntrySlice[K, V] {
	entries := make(EntrySlice[K, V], 0, len(m))
	for k, v := range m {
		entries = append(entries, Entry[K, V]{Key: k, Value: v})
	}
	return entries
}

// Len gets the number of entries.
func (s EntrySlice[K, V]) Len() int {
	return len(s)
}

// Key gets the key of the entry at the index.
func (s EntrySlice[K, V]) Key(index int) K {
	return s[index].Key
}

// Value gets the value of the entry at the index.
func (s EntrySlice[K, V]) Value(index int) V {
	return s[index].Value
}

// MapEntries gets the entries, each value mapped by the fn when it is got.
func MapEntries[K, V, T any](entries []Entry[K, V], f func(V) T) Entries[K, T] {
	return mappedEntries[K, V, T]{entries: entries, f: f}
}

// mappedEntries is a slice of entries, each value mapped by a fn when it is got.
type mappedEntries[K, V, T any] struct {
	entries []Entry[K, V]
	f       func(V) T
}

// Len gets the number of entries.
func (m mappedEntries[K, V, T]) Len() int {
	return len(m.entries)
}

// Key gets the key of the entry at the index.
func (m mappedEntries[K, V, T]) Key(index int) K {
	return m.entries[index].Key
}

// Value gets the value of the entry at the index, mapped.
func (m mappedEntries[K, V, T]) Value(index int) T {
	return m.f(m.entries[index].Value)
}

// Len gets the number of the elements or the entries, which nil has none of.
func Len(c interface{ Len() int }) int {
	if c == nil {
		return 0
	}
	return c.Len()
}

// MapOption gets the value of the option mapped by the fn, or absent when it is absent.
func MapOption[T, U any](o Option[T], f func(T) U) Option[U] {
	if !o.Valid {
		return None[U]()
	}
	return Some(f(o.Value))
}

// MapPointer gets a pointer to the value of the pointer mapped by the fn, or nil when it is nil.
func MapPointer[T, U any](p *T, f func(*T) U) *U {
	if p == nil {
		return nil
	}
	v := f(p)
	return &v
}
