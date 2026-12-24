package tests

import (
	"bytes"
	"reflect"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/services"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/nested"
)

// redact clears the field with the tag number of any packet.
func redact(t *testing.T, packet protopacket.Packet, encoded []byte, tag uint16) []byte {
	t.Helper()
	if err := protopacket.Unmarshal(encoded, packet); err != nil {
		t.Fatal(err)
	}
	packet.PacketFields().Clear(tag)
	redacted, err := protopacket.Marshal(packet)
	if err != nil {
		t.Fatal(err)
	}
	return redacted
}

func TestStructFields(t *testing.T) {
	point := nested.Point{X: 1, Y: 2}
	fields := point.PacketFields()
	if len(fields.Known) != 2 || fields.Unknown != nil {
		t.Fatalf("fields: %+v", fields)
	}
	if fields.Known[0].Name != "x" || fields.Known[0].Tag != 0 || fields.Known[1].Name != "y" {
		t.Errorf("fields: %+v", fields.Known)
	}
	y, ok := fields.ByName("y")
	if !ok || y.Get() != point.Y {
		t.Fatalf("y: %+v, %v", y, ok)
	}

	// a field refers to the value
	if err := y.Set(point.Y + 5); err != nil || point.Y != 7 {
		t.Errorf("set: %v, %+v", err, point)
	}
	if err := y.Set("7"); err == nil || point.Y != 7 {
		t.Errorf("a value of another type: %v, %+v", err, point)
	}
	if err := y.Set(nil); err == nil {
		t.Error("expected an error for nil")
	}
	y.Clear()
	if point.Y != 0 {
		t.Errorf("clear: %+v", point)
	}

	// a struct has no tag numbers and no unknown fields
	if _, ok := fields.ByName("z"); ok {
		t.Error("expected no field z")
	}
	if _, ok := fields.ByTag(0); ok || fields.Clear(1) {
		t.Error("expected no tag numbers")
	}
}

func TestMessageFields(t *testing.T) {
	request := services.GreetRequest{Name: protopacket.Some("Ada")}
	fields := request.PacketFields()
	name, ok := fields.ByTag(1)
	if !ok || name.Name != "name" || name.Get() != protopacket.Some("Ada") {
		t.Fatalf("name: %+v, %v", name, ok)
	}
	if err := name.Set(protopacket.Some("Bob")); err != nil || request.Name.Value != "Bob" {
		t.Errorf("set: %v, %+v", err, request)
	}
	if !fields.Clear(1) || request.Name.Valid || fields.Clear(1) {
		t.Errorf("clear: %+v", request)
	}

	// the unknown fields stay in tag order
	for _, tag := range []uint16{9, 3, 70, 5} {
		fields.Unknown.Set(tag, []byte{byte(tag)})
	}
	fields.Unknown.Set(5, []byte{55})
	want := protopacket.UnknownFields{
		{Tag: 3, Value: []byte{3}},
		{Tag: 5, Value: []byte{55}},
		{Tag: 9, Value: []byte{9}},
		{Tag: 70, Value: []byte{70}},
	}
	if !reflect.DeepEqual(request.UnknownFields, want) {
		t.Errorf("unknown: %+v", request.UnknownFields)
	}
	if value, ok := request.UnknownFields.Get(5); !ok || !bytes.Equal(value, []byte{55}) {
		t.Errorf("get: %v, %v", value, ok)
	}
	if _, ok := request.UnknownFields.Get(4); ok || fields.Clear(4) {
		t.Error("expected no field 4")
	}
	encoded, err := request.MarshalBinary()
	if err != nil {
		t.Fatal(err)
	}

	// any packet drops a field its schema doesn't have, and keeps the others
	encoded = redact(t, &services.GreetRequest{}, encoded, 9)
	var kept services.GreetRequest
	if err := kept.UnmarshalBinary(encoded); err != nil {
		t.Fatal(err)
	}
	if _, ok := kept.UnknownFields.Get(9); ok || len(kept.UnknownFields) != 3 {
		t.Errorf("kept: %+v", kept.UnknownFields)
	}
	for _, tag := range []uint16{3, 5, 70} {
		if !kept.PacketFields().Clear(tag) {
			t.Errorf("expected the field %d", tag)
		}
	}
	if encoded, err = kept.MarshalBinary(); err != nil || len(encoded) != 0 {
		t.Errorf("empty: %v, %v", encoded, err)
	}
}

func TestEveryPacketHasFields(t *testing.T) {
	// the fields of an empty message are its unknown fields, and each pointer is a field of the value
	var response services.GreetResponse
	for _, field := range response.PacketFields().Known {
		if reflect.ValueOf(field.Pointer).Kind() != reflect.Pointer {
			t.Errorf("%s isn't a pointer: %T", field.Name, field.Pointer)
		}
	}
	greeting, ok := response.PacketFields().ByName("greeting")
	if !ok || greeting.Pointer != any(&response.Greeting) {
		t.Errorf("greeting: %+v, %v", greeting, ok)
	}
}
