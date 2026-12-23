package protopacket

import "slices"

// The editors of the elements of encoded lists, arrays, sets and maps, which the generated bufs
// use.
//
// An element is given as its encoding, and the sizes of the elements are like the sizes of the
// views.

// SetArrayElement sets the element at the index of the array of the count at the offset, in place.
func SetArrayElement(b []byte, offset, count, size, index int, value []byte) error {
	if index < 0 || index >= count {
		return ErrIndexOutOfRange
	}
	if size == SizeBit {
		SetBit(b, offset+index/8, uint8(index%8), value[0] != 0)
	} else {
		copy(b[offset+size*index:], value)
	}
	return nil
}

// ListWithElement gets the checked list with the element at the index set to the value.
func ListWithElement(list []byte, size, index int, value []byte) ([]byte, error) {
	l := NewListRef[[]byte](list, size, nil)
	if index < 0 || index >= l.n {
		return nil, ErrIndexOutOfRange
	}
	elements := l.encodings()
	elements[index] = value
	return encodeList(elements, l.size)
}

// ArrayWithElement gets the checked array of the count of elements with the element at the index
// set to the value.
func ArrayWithElement(array []byte, count, size, index int, value []byte) ([]byte, error) {
	if index < 0 || index >= count {
		return nil, ErrIndexOutOfRange
	}
	elements := NewArrayRef[[]byte](array, count, size, nil).encodings()
	elements[index] = value
	e := NewEncoder(nil)
	e.array(elements, size)
	return e.Finish(nil)
}

// SetWithElement gets the checked set with the element added in order, and whether it wasn't in the
// set.
//
// A set that has the element already is left as it is, and gets no bytes.
func SetWithElement[T any](s SetRef[T], element []byte) ([]byte, bool, error) {
	index, ok := s.find(element)
	if ok {
		return nil, false, nil
	}
	added, err := encodeList(slices.Insert(s.list.encodings(), index, element), s.list.size)
	return added, err == nil, err
}

// SetWithoutElement gets the checked set without the element, and whether it was in the set.
//
// A set without the element is left as it is, and gets no bytes.
func SetWithoutElement[T any](s SetRef[T], element []byte) ([]byte, bool, error) {
	index, ok := s.find(element)
	if !ok {
		return nil, false, nil
	}
	removed, err := encodeList(slices.Delete(s.list.encodings(), index, index+1), s.list.size)
	return removed, err == nil, err
}

// MapWithEntry gets the checked map with the key set to the value, where a new key is added in order.
func MapWithEntry[K, V any](m MapRef[K, V], key, value []byte) ([]byte, error) {
	keys, values := m.keys.encodings(), m.values.encodings()
	index, ok := m.find(key)
	if ok {
		values[index] = value
	} else {
		keys = slices.Insert(keys, index, key)
		values = slices.Insert(values, index, value)
	}
	return encodeMap(keys, values, m.keys.size, m.values.size)
}

// MapWithoutEntry gets the checked map without the entry of the key, and whether it was in the map.
//
// A map without the key is left as it is, and gets no bytes.
func MapWithoutEntry[K, V any](m MapRef[K, V], key []byte) ([]byte, bool, error) {
	index, ok := m.find(key)
	if !ok {
		return nil, false, nil
	}
	keys := slices.Delete(m.keys.encodings(), index, index+1)
	values := slices.Delete(m.values.encodings(), index, index+1)
	removed, err := encodeMap(keys, values, m.keys.size, m.values.size)
	return removed, err == nil, err
}

// encodings gets the encodings of the elements, with room for one more.
func (l ListRef[T]) encodings() [][]byte {
	elements := make([][]byte, l.n, l.n+1)
	for i := range elements {
		elements[i] = l.bytesAt(i)
	}
	return elements
}

// find gets the index of the encoded element, or where it would go, and whether the set has it.
func (s SetRef[T]) find(element []byte) (int, bool) {
	if s.list.n == 0 {
		return 0, false
	}
	return search(s.list, s.list.read(element), s.compare)
}

// find gets the index of the encoded key, or where it would go, and whether the map has it.
func (m MapRef[K, V]) find(key []byte) (int, bool) {
	if m.keys.n == 0 {
		return 0, false
	}
	return search(m.keys, m.keys.read(key), m.compare)
}

// encodeList encodes the list of the encoded elements of the size, where no elements are no bytes.
func encodeList(elements [][]byte, size int) ([]byte, error) {
	e := NewEncoder(nil)
	switch {
	case len(elements) == 0:
	case size == SizeBit:
		e.buf = appendBits(e.buf, encodedBits(elements), true)
	case size > 0:
		e.elements(elements)
	default:
		e.Count(len(elements))
		e.elementsWithEnds(elements)
	}
	e.Limit(0)
	return e.Finish(nil)
}

// encodeMap encodes the map of the encoded keys and values of the sizes, where no entries are no
// bytes.
func encodeMap(keys, values [][]byte, keySize, valueSize int) ([]byte, error) {
	if len(keys) == 0 {
		return nil, nil
	}
	list, err := encodeList(keys, keySize)
	if err != nil {
		return nil, err
	}
	e := NewEncoder(nil)
	end := e.Reserve(4)
	e.Bytes(list)
	e.End(end, 0)
	e.array(values, valueSize)
	e.Limit(0)
	return e.Finish(nil)
}

// array writes the array of the encoded elements of the size.
func (e *Encoder) array(elements [][]byte, size int) {
	switch {
	case size == SizeBit:
		e.buf = appendBits(e.buf, encodedBits(elements), false)
	case size >= 0:
		e.elements(elements)
	default:
		e.elementsWithEnds(elements)
	}
}

// elements writes the encoded elements, one after another.
func (e *Encoder) elements(elements [][]byte) {
	for _, element := range elements {
		e.Bytes(element)
	}
}

// elementsWithEnds writes the end list of the encoded elements, and then the elements.
func (e *Encoder) elementsWithEnds(elements [][]byte) {
	if len(elements) == 0 {
		return
	}
	ends := e.Reserve(4 * (len(elements) - 1))
	for i, element := range elements {
		if i > 0 {
			e.End(ends, i-1)
		}
		e.Bytes(element)
	}
}

// encodedBits gets the bools of the encoded bool elements.
func encodedBits(elements [][]byte) []bool {
	bits := make([]bool, len(elements))
	for i, element := range elements {
		bits[i] = element[0] != 0
	}
	return bits
}
