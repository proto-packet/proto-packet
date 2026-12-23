package tests

import (
	"bytes"
	"errors"
	"math"
	"slices"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/bitsets"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/keys"
	timeOfDay "github.com/proto-packet/proto-packet/test/test-go/schema/time_of_day"
)

// TestBitsets checks the bits of a bitset, its order and its encoding.
func TestBitsets(t *testing.T) {
	bits := []bool{true, false, false, true, true, false, true, false, false, true}
	bitset := protopacket.NewBitset(bits...)
	if bitset.Len() != 10 || !bitset.Get(3) || bitset.Get(5) || !slices.Equal(bitset.Bits(), bits) {
		t.Fatalf("bits %v", bitset.Bits())
	}

	// a bitset is ordered by its first bit that differs, and then by its length
	for _, c := range [][2][]bool{
		{{}, {false}},
		{{false, true}, {true}},
		{{true, false}, {true, false, false}},
	} {
		if protopacket.NewBitset(c[0]...).Compare(protopacket.NewBitset(c[1]...)) >= 0 {
			t.Errorf("%v isn't less than %v", c[0], c[1])
		}
	}

	// a bitset is its bits and then a 1 bit, and no bits are no bytes
	for _, c := range []struct {
		bits []bool
		hex  string
	}{{nil, ""}, {[]bool{true}, "03"}, {[]bool{false}, "02"}, {[]bool{true, false, true}, "0d"}} {
		value := bitsets.BitsetMessage{One: protopacket.Some(protopacket.NewBitset(c.bits...))}
		b := encode(t, &value)
		if !bytes.HasSuffix(b, unhex(t, c.hex)) {
			t.Errorf("bits %v: % x", c.bits, b)
		}
	}

	// the last byte has the 1 bit
	for _, bad := range []string{`{"one":true}`, `{"one":[1]}`} {
		var value bitsets.BitsetMessage
		if err := value.UnmarshalJSON([]byte(bad)); err == nil {
			t.Errorf("read %s", bad)
		}
	}
	value := bitsets.BitsetFields{One: protopacket.NewBitset(true, false)}
	b := encode(t, &value)
	b[len(b)-1] = 0
	if err := value.UnmarshalBinary(b); !errors.Is(err, protopacket.ErrInvalidBitPadding) {
		t.Fatalf("decoded the bitset % x: %v", b, err)
	}
}

// TestTimeOfDay checks the parts and the range of a time of day.
func TestTimeOfDay(t *testing.T) {
	last, ok := protopacket.TimeOfDayOf(23, 59, 59, 999_999_999)
	if !ok || last != protopacket.Day-1 || last.String() != "23:59:59.999999999" {
		t.Fatalf("time %v", last)
	}
	for _, parts := range [][4]int{
		{24, 0, 0, 0}, {0, 60, 0, 0}, {0, 0, 60, 0}, {0, 0, 0, 1_000_000_000},
	} {
		if _, ok := protopacket.TimeOfDayOf(parts[0], parts[1], parts[2], parts[3]); ok {
			t.Errorf("created the time %v", parts)
		}
	}
	value := timeOfDay.Hours{Opens: last}
	b := encode(t, &value)
	if err := value.UnmarshalBinary(b); err != nil || value.Opens != last {
		t.Fatalf("decoded %v: %v", value, err)
	}
	b[7]++
	if err := value.UnmarshalBinary(b); !errors.Is(err, protopacket.ErrInvalidTimeOfDay) {
		t.Fatalf("decoded a day: %v", err)
	}
	for _, text := range []string{`"24:00:00"`, `"12:00"`, `"12:00:00."`, `"12:00:00.0000000001"`} {
		if err := value.UnmarshalJSON([]byte(`{"opens":` + text + `,"closes":"00:00:00"}`)); err == nil {
			t.Errorf("read %s", text)
		}
	}
}

// TestKeyOrder checks that map keys are written in the order of the format, whatever their order.
//
// Equal keys fail, like two NaN keys of a Go map.
func TestKeyOrder(t *testing.T) {
	value := keys.KeyOrder{
		Signed: map[int32]uint8{-1: 1, 1: 2, math.MinInt32: 3, 0: 4, math.MaxInt32: 5},
		Chars:  map[rune]uint8{'b': 1, 'a': 2, '\U0010FFFF': 3, 0: 4},
		Floats: map[float32]uint8{1.5: 1, -1.5: 2, 0: 3, float32(math.Inf(-1)): 4},
		Lists:  []protopacket.Entry[[]byte, uint8]{{Key: []byte{1, 0}}, {Key: nil}, {Key: []byte{1}}},
		Arrays: map[[2]uint16]uint8{{1, 0}: 1, {0, 9}: 2, {1, 1}: 3},
	}
	b := encode(t, &value)
	var read keys.KeyOrder
	if err := read.UnmarshalBinary(b); err != nil {
		t.Fatal(err)
	}
	if again := encode(t, &read); !bytes.Equal(again, b) || read.Compare(&value) != 0 {
		t.Fatalf("read %+v", read)
	}
	if read.Lists[0].Key != nil || len(read.Lists[1].Key) != 1 {
		t.Fatalf("lists %v", read.Lists)
	}

	value.Lists = append(value.Lists, protopacket.Entry[[]byte, uint8]{Key: []byte{1}})
	if _, err := value.MarshalBinary(); !errors.Is(err, protopacket.ErrInvalidMap) {
		t.Fatalf("encoded equal keys: %v", err)
	}
	value.Lists = nil
	nan := float32(math.NaN())
	value.Floats = map[float32]uint8{nan: 1, nan: 2}
	if _, err := value.MarshalBinary(); !errors.Is(err, protopacket.ErrInvalidMap) {
		t.Fatalf("encoded two NaN keys: %v", err)
	}
}
