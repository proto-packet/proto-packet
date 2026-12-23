package tests

import (
	"errors"
	"slices"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/boxing"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/lists"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/nested"
	optionalFields "github.com/proto-packet/proto-packet/test/test-go/schema/structs/optional_fields"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/sets"
)

// TestStructRoundTrip encodes a struct, writes it as JSON, and reads both back.
func TestStructRoundTrip(t *testing.T) {
	point := nested.Point{X: 1, Y: 2}
	b := encode(t, &point)
	if want := unhex(t, "0100000002000000"); !slices.Equal(b, want) {
		t.Fatalf("got %x, want %x", b, want)
	}
	var decoded nested.Point
	if err := decoded.UnmarshalBinary(b); err != nil || decoded != point {
		t.Fatalf("decoded %+v: %v", decoded, err)
	}
	if text := toJSON(t, &point); text != `{"x":1,"y":2}` {
		t.Fatalf("JSON %s", text)
	}
	var read nested.Point
	if err := read.UnmarshalJSON([]byte(` { "y" : 2 , "x" : 1 , "z" : [ null ] } `)); err != nil {
		t.Fatal(err)
	}
	if read.Compare(&point) != 0 {
		t.Fatalf("read %+v", read)
	}
}

// TestStructOptionalFields checks that an absent field is zeros, and isn't written as JSON.
func TestStructOptionalFields(t *testing.T) {
	fields := optionalFields.IntegerFields{One: protopacket.Some[uint8](7)}
	var decoded optionalFields.IntegerFields
	if err := decoded.UnmarshalBinary(encode(t, &fields)); err != nil {
		t.Fatal(err)
	}
	if !decoded.One.Valid || decoded.One.Value != 7 || decoded.Two.Valid || decoded.Ten.Valid {
		t.Fatalf("decoded %+v", decoded)
	}
	if text := toJSON(t, &fields); text != `{"one":7}` {
		t.Fatalf("JSON %s", text)
	}
	var read optionalFields.IntegerFields
	if err := read.UnmarshalJSON([]byte(`{"one":null,"two":3}`)); err != nil {
		t.Fatal(err)
	}
	if read.One.Valid || read.Two.Value != 3 || read.Three.Valid {
		t.Fatalf("read %+v", read)
	}
	for _, dup := range []string{
		`{"one":1,"one":2}`,
		`{"one":null,"two":3,"one":7}`,
		`{"one":7,"one":null}`,
		`{"one":null,"one":null}`,
	} {
		if err := read.UnmarshalJSON([]byte(dup)); err == nil {
			t.Fatalf("read a repeated field: %s", dup)
		}
	}
}

// TestStructJSONArray checks that a struct reads from a JSON array of all of its fields in order.
func TestStructJSONArray(t *testing.T) {
	var point nested.Point
	if err := point.UnmarshalJSON([]byte(` [ 1 , 2 ] `)); err != nil {
		t.Fatal(err)
	}
	if point != (nested.Point{X: 1, Y: 2}) {
		t.Fatalf("read %+v", point)
	}
	for _, text := range []string{`[]`, `[1]`, `[1,2,3]`, `[1,null]`, `[1,2`} {
		if err := point.UnmarshalJSON([]byte(text)); err == nil {
			t.Errorf("read %s", text)
		}
	}
	var tree lists.Tree
	if err := tree.UnmarshalJSON([]byte(`[1,[[2,[]],{"value":3,"children":[]}]]`)); err != nil {
		t.Fatal(err)
	}
	if len(tree.Children) != 2 || tree.Children[0].Value != 2 || tree.Children[1].Value != 3 {
		t.Fatalf("read %+v", tree)
	}
	var read optionalFields.IntegerFields
	text := `[7,null,null,null,null,null,null,null,null,"-1"]`
	if err := read.UnmarshalJSON([]byte(text)); err != nil {
		t.Fatal(err)
	}
	if read.One.Value != 7 || read.Two.Valid || read.Ten.Value != protopacket.Int128From(-1) {
		t.Fatalf("read %+v", read)
	}
	if err := read.UnmarshalJSON([]byte(`[7]`)); err == nil {
		t.Fatal("read an array without its absent fields")
	}
}

// TestStructBoxes checks that a nil box of a value that is always there is its zero value.
func TestStructBoxes(t *testing.T) {
	fields := boxing.BoxedFields{Five: boxing.ColorRed}
	var decoded boxing.BoxedFields
	if err := decoded.UnmarshalBinary(encode(t, &fields)); err != nil {
		t.Fatal(err)
	}
	if decoded.One == nil || *decoded.One != (boxing.Point{}) || decoded.Two != nil {
		t.Fatalf("decoded %+v", decoded)
	}
	if decoded.Compare(&fields) != 0 {
		t.Fatal("a nil box isn't equal to its zero value")
	}
	if text := toJSON(t, &fields); text != `{"one":{"x":0,"y":0},"three":[0,0,0],"five":"Red"}` {
		t.Fatalf("JSON %s", text)
	}
}

// TestStructEnumZero checks that an enum that isn't set can't be encoded.
func TestStructEnumZero(t *testing.T) {
	_, err := protopacket.Marshal(&boxing.BoxedFields{})
	if !errors.Is(err, protopacket.ErrInvalidEnum) {
		t.Fatalf("got %v", err)
	}
	if _, err := protopacket.MarshalJSON(&boxing.BoxedFields{}); err == nil {
		t.Fatal("wrote an enum of the tag 0")
	}
}

// TestStructSets checks that a set is written in order, and that its elements can't repeat.
func TestStructSets(t *testing.T) {
	fields := sets.SetFields{One: []uint32{3, 1, 2}, Two: []string{"b", "a"}}
	var decoded sets.SetFields
	if err := decoded.UnmarshalBinary(encode(t, &fields)); err != nil {
		t.Fatal(err)
	}
	if !slices.Equal(decoded.One, []uint32{1, 2, 3}) ||
		!slices.Equal(decoded.Two, []string{"a", "b"}) {
		t.Fatalf("decoded %+v", decoded)
	}
	if !slices.Equal(fields.One, []uint32{3, 1, 2}) {
		t.Fatal("encoding changed the set")
	}
	rest := `"three":[],"four":[],"five":[],"seven":[],"eight":[]}`
	if text := toJSON(t, &fields); text != `{"one":[1,2,3],"two":["a","b"],`+rest {
		t.Fatalf("JSON %s", text)
	}
	fields.One = []uint32{1, 1}
	if _, err := protopacket.Marshal(&fields); !errors.Is(err, protopacket.ErrInvalidSet) {
		t.Fatalf("got %v", err)
	}
	var read sets.SetFields
	if err := read.UnmarshalJSON([]byte(`{"one":[2,2],"two":[],` + rest)); err == nil {
		t.Fatal("read a repeated element")
	}
}

// TestStructDecodeErrors checks the reasons of bytes that aren't an encoding.
func TestStructDecodeErrors(t *testing.T) {
	var point nested.Point
	for _, c := range []struct {
		hex  string
		kind protopacket.ErrorKind
	}{
		{"01000000020000", protopacket.KindTooShort},
		{"010000000200000000", protopacket.KindTooLong},
	} {
		err := point.UnmarshalBinary(unhex(t, c.hex))
		var e *protopacket.Error
		if !errors.As(err, &e) || e.Kind != c.kind {
			t.Errorf("%s: got %v", c.hex, err)
		}
	}
	var fields optionalFields.IntegerFields
	b := encode(t, &fields)
	b[0] = 1
	if err := fields.UnmarshalBinary(b); !errors.Is(err, protopacket.ErrInvalidOptional) {
		t.Fatalf("absent value with a byte that isn't 0: %v", err)
	}
}
