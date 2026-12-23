package tests

import (
	"bytes"
	"errors"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	emptyCases "github.com/proto-packet/proto-packet/test/test-go/schema/variants/empty_cases"
	variantFields "github.com/proto-packet/proto-packet/test/test-go/schema/variants/fields"
	"github.com/proto-packet/proto-packet/test/test-go/schema/variants/shapes"
)

// TestVariantCases checks a case in binary and in JSON.
func TestVariantCases(t *testing.T) {
	var shape shapes.Shape = &shapes.ShapeCircle{Value: 5}
	b := encode(t, shape)
	if want := unhex(t, "010005000000"); !bytes.Equal(b, want) {
		t.Fatalf("got %x", b)
	}
	decoded, err := shapes.UnmarshalShape(b)
	if circle, ok := decoded.(*shapes.ShapeCircle); err != nil || !ok || circle.Value != 5 {
		t.Fatalf("decoded %#v: %v", decoded, err)
	}
	if text := toJSON(t, shape); text != `{"Circle":5}` {
		t.Fatalf("JSON %s", text)
	}
	read, err := shapes.UnmarshalShapeJSON([]byte(`{"1":"BQAAAA=="}`))
	if circle, ok := read.(*shapes.ShapeCircle); err != nil || !ok || circle.Value != 5 {
		t.Fatalf("read %#v: %v", read, err)
	}
	for _, text := range []string{
		`{}`, `"Circle"`, `{"Circle":5,"Text":"a"}`, `{"Triangle":1}`, `{"01":"AA=="}`,
	} {
		if _, err := shapes.UnmarshalShapeJSON([]byte(text)); err == nil {
			t.Errorf("read %s", text)
		}
	}
}

// TestVariantUnrecognizedCases checks that a case of a tag number the schema doesn't have is kept.
//
// The case is written back as it was.
func TestVariantUnrecognizedCases(t *testing.T) {
	b := unhex(t, "09000102")
	decoded, err := shapes.UnmarshalShape(b)
	unknown, ok := decoded.(*shapes.ShapeUnrecognized)
	if err != nil || !ok || unknown.Tag != 9 || !bytes.Equal(unknown.Value, []byte{1, 2}) {
		t.Fatalf("decoded %#v: %v", decoded, err)
	}
	if !bytes.Equal(encode(t, decoded), b) {
		t.Fatal("the case wasn't written back")
	}
	text := toJSON(t, decoded)
	if text != `{"9":"AQI="}` {
		t.Fatalf("JSON %s", text)
	}
	read, err := shapes.UnmarshalShapeJSON([]byte(text))
	if err != nil || !bytes.Equal(encode(t, read), b) {
		t.Fatalf("read %#v: %v", read, err)
	}
}

// TestVariantEmptyCases checks a case without a value, which is its name in JSON.
func TestVariantEmptyCases(t *testing.T) {
	var signal emptyCases.Signal = &emptyCases.SignalStop{}
	if text := toJSON(t, signal); text != `"Stop"` {
		t.Fatalf("JSON %s", text)
	}
	for _, text := range []string{`"Stop"`, `{"Stop":null}`, `{"2":""}`} {
		read, err := emptyCases.UnmarshalSignalJSON([]byte(text))
		if _, ok := read.(*emptyCases.SignalStop); err != nil || !ok {
			t.Errorf("read %s: %#v, %v", text, read, err)
		}
	}
	for _, text := range []string{`{"Stop":1}`, `{"2":"AA=="}`} {
		if _, err := emptyCases.UnmarshalSignalJSON([]byte(text)); err == nil {
			t.Errorf("read %s", text)
		}
	}
}

// TestVariantNil checks that a variant field without a case can't be encoded.
func TestVariantNil(t *testing.T) {
	fields := variantFields.VariantFields{}
	if _, err := protopacket.Marshal(&fields); !errors.Is(err, protopacket.ErrInvalidVariant) {
		t.Fatalf("got %v", err)
	}
	fields.One = &shapes.ShapeFlag{Value: true}
	var decoded variantFields.VariantFields
	if err := decoded.UnmarshalBinary(encode(t, &fields)); err != nil {
		t.Fatal(err)
	}
	if flag, ok := decoded.One.(*shapes.ShapeFlag); !ok || !flag.Value || decoded.Two.Valid {
		t.Fatalf("decoded %#v", decoded)
	}
}
