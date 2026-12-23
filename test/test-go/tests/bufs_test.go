package tests

import (
	"bytes"
	"fmt"
	"reflect"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/messages/collections"
	"github.com/proto-packet/proto-packet/test/test-go/schema/messages/fields"
	structFields "github.com/proto-packet/proto-packet/test/test-go/schema/structs/fields"
)

// steps makes pseudo-random numbers, so a test goes through many orders of changes, the same ones each time.
type steps struct {
	state uint64
}

// next gets the next number below the limit.
func (s *steps) next(limit uint64) uint64 {
	s.state = s.state*6364136223846793005 + 1442695040888963407
	return (s.state >> 33) % limit
}

// nextBits gets the next number of 64 bits, from three steps.
func (s *steps) nextBits() uint64 {
	return s.next(1<<31)<<33 | s.next(1<<31)<<2 | s.next(4)
}

// maybe gets the value, or none for a third of the steps.
func maybe[T any](s *steps, value func() T) protopacket.Option[T] {
	if s.next(3) == 0 {
		return protopacket.None[T]()
	}
	return protopacket.Some(value())
}

// convert gets the option of the value, converted.
func convert[T, U any](value protopacket.Option[T], f func(T) U) protopacket.Option[U] {
	if !value.Valid {
		return protopacket.None[U]()
	}
	return protopacket.Some(f(value.Value))
}

// checkBuf checks that the buf is the encoding of the native value.
func checkBuf(t *testing.T, what string, buf interface{ MarshalBinary() ([]byte, error) }, native protopacket.Encodable) {
	t.Helper()
	got, err := buf.MarshalBinary()
	if err != nil {
		t.Fatalf("%s: %v", what, err)
	}
	if want := encode(t, native); !bytes.Equal(got, want) {
		t.Fatalf("%s\n got: %x\nwant: %x", what, got, want)
	}
}

// must fails the test with the error.
func must(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}

func TestIntegerFieldsBuf(t *testing.T) {
	// a field that is added or removed moves the others in place, and the buf stays the encoding of
	// the native message
	s := &steps{state: 7}
	for run := range 20 {
		var native fields.IntegerFields
		buf, err := fields.IntegerFieldsBufOf(&native)
		must(t, err)
		for step := range 100 {
			field := s.next(10)
			value := maybe(s, s.nextBits)
			switch field {
			case 0:
				native.One = convert(value, func(v uint64) uint8 { return uint8(v) })
				must(t, buf.SetOne(native.One))
			case 1:
				native.Two = convert(value, func(v uint64) uint16 { return uint16(v) })
				must(t, buf.SetTwo(native.Two))
			case 2:
				native.Three = convert(value, func(v uint64) uint32 { return uint32(v) })
				must(t, buf.SetThree(native.Three))
			case 3:
				native.Four = value
				must(t, buf.SetFour(native.Four))
			case 4:
				native.Five = convert(value, func(v uint64) protopacket.Uint128 { return protopacket.Uint128{Hi: v, Lo: ^v} })
				must(t, buf.SetFive(native.Five))
			case 5:
				native.Six = convert(value, func(v uint64) int8 { return int8(v) })
				must(t, buf.SetSix(native.Six))
			case 6:
				native.Seven = convert(value, func(v uint64) int16 { return int16(v) })
				must(t, buf.SetSeven(native.Seven))
			case 7:
				native.Eight = convert(value, func(v uint64) int32 { return int32(v) })
				must(t, buf.SetEight(native.Eight))
			case 8:
				native.Nine = convert(value, func(v uint64) int64 { return int64(v) })
				must(t, buf.SetNine(native.Nine))
			default:
				native.Ten = convert(value, func(v uint64) protopacket.Int128 { return protopacket.Int128{Hi: int64(v), Lo: ^v} })
				must(t, buf.SetTen(native.Ten))
			}
			checkBuf(t, fmt.Sprintf("run %d, step %d", run, step), &buf, &native)
			if decoded := buf.Decode(); !same(reflect.ValueOf(decoded), reflect.ValueOf(native)) {
				t.Fatalf("run %d, step %d: decode %#v, want %#v", run, step, decoded, native)
			}
		}
		b, err := buf.MarshalBinary()
		must(t, err)
		_, err = fields.NewIntegerFieldsBuf(b)
		must(t, err)
	}
}

func TestCollectionsBuf(t *testing.T) {
	// the values of a field of a variable size move in place too
	s := &steps{state: 11}
	for run := range 20 {
		var native collections.Collections
		buf, err := collections.CollectionsBufOf(&native)
		must(t, err)
		for step := range 100 {
			present := s.next(3) != 0
			n := int(s.next(4))
			switch s.next(3) {
			case 0:
				native.One = protopacket.None[[]uint32]()
				if present {
					value := make([]uint32, n)
					for i := range value {
						value[i] = uint32(i)
					}
					native.One = protopacket.Some(value)
				}
				must(t, buf.SetOne(native.One))
			case 1:
				native.Two = protopacket.None[[]string]()
				if present {
					value := make([]string, n)
					for i := range value {
						value[i] = strings.Repeat("x", i)
					}
					native.Two = protopacket.Some(value)
				}
				must(t, buf.SetTwo(native.Two))
			default:
				native.Four = protopacket.None[[3]uint16]()
				if present {
					native.Four = protopacket.Some([3]uint16{uint16(n), uint16(n), uint16(n)})
				}
				must(t, buf.SetFour(native.Four))
			}
			what := fmt.Sprintf("run %d, step %d", run, step)
			checkBuf(t, what, &buf, &native)
			checkRef(t, what, reflect.ValueOf(buf.Ref()), reflect.ValueOf(native))
		}
		b, err := buf.MarshalBinary()
		must(t, err)
		_, err = collections.NewCollectionsBuf(b)
		must(t, err)
	}
}

func TestIntegerFieldsMut(t *testing.T) {
	// a mut sets a header field of a struct in place
	s := &steps{state: 13}
	mut, err := structFields.NewIntegerFieldsMut(encode(t, &structFields.IntegerFields{}))
	must(t, err)
	var native structFields.IntegerFields
	for step := range 100 {
		value := s.nextBits()
		switch s.next(4) {
		case 0:
			native.One = uint8(value)
			must(t, mut.SetOne(native.One))
		case 1:
			native.Four = value
			must(t, mut.SetFour(native.Four))
		case 2:
			native.Five = protopacket.Uint128{Hi: value, Lo: ^value}
			must(t, mut.SetFive(native.Five))
		default:
			native.Eight = int32(value)
			must(t, mut.SetEight(native.Eight))
		}
		if want := encode(t, &native); !bytes.Equal(mut, want) {
			t.Fatalf("step %d\n got: %x\nwant: %x", step, []byte(mut), want)
		}
		if decoded := mut.Ref().Decode(); !reflect.DeepEqual(decoded, native) {
			t.Fatalf("step %d: decode %#v, want %#v", step, decoded, native)
		}
	}
}
