package tests

import (
	"bytes"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/messages/versions"
)

// versionTwo gets a message of the later version, with every field.
func versionTwo() *versions.VersionTwo {
	return &versions.VersionTwo{
		IsNew: protopacket.Some(true),
		Id:    protopacket.Some[uint32](7),
		Score: protopacket.Some[float32](1.5),
		Name:  protopacket.Some("a"),
		Notes: protopacket.Some([]string{"x"}),
	}
}

// TestMessageUnknownFields checks that an older reader keeps the fields of its unknown tags.
//
// They are written back in binary and in JSON.
func TestMessageUnknownFields(t *testing.T) {
	b := encode(t, versionTwo())
	var one versions.VersionOne
	if err := one.UnmarshalBinary(b); err != nil {
		t.Fatal(err)
	}
	if one.Id.Value != 7 || one.Name.Value != "a" || len(one.UnknownFields) != 3 {
		t.Fatalf("decoded %+v", one)
	}
	for i, tag := range []uint16{1, 3, 5} {
		if one.UnknownFields[i].Tag != tag {
			t.Fatalf("unknown fields %+v", one.UnknownFields)
		}
	}
	if !bytes.Equal(encode(t, &one), b) {
		t.Fatal("the unknown fields weren't written back")
	}
	text := toJSON(t, &one)
	if want := `{"id":7,"name":"a","1":"AQ==","3":"AADAPw==","5":"AQAAAHg="}`; text != want {
		t.Fatalf("JSON %s, want %s", text, want)
	}
	var read versions.VersionOne
	if err := read.UnmarshalJSON([]byte(text)); err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(encode(t, &read), b) {
		t.Fatal("the unknown fields weren't read from JSON")
	}
	var two versions.VersionTwo
	if err := two.UnmarshalJSON([]byte(text)); err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(encode(t, &two), b) || len(two.UnknownFields) != 0 {
		t.Fatalf("read %+v", two)
	}
}

// TestMessageAbsentFields checks that a message without fields has no bytes.
//
// A null field is absent.
func TestMessageAbsentFields(t *testing.T) {
	if b := encode(t, &versions.VersionOne{}); len(b) != 0 {
		t.Fatalf("got %x", b)
	}
	var one versions.VersionOne
	if err := one.UnmarshalJSON([]byte(`{"id":null,"name":"n","other":1,"07":"AA=="}`)); err != nil {
		t.Fatal(err)
	}
	if one.Id.Valid || one.Name.Value != "n" || len(one.UnknownFields) != 0 {
		t.Fatalf("read %+v", one)
	}
}

// TestMessageFieldsByTag checks that a field can be read by its tag from the bytes of its value.
//
// A field is only read once.
func TestMessageFieldsByTag(t *testing.T) {
	var one versions.VersionOne
	if err := one.UnmarshalJSON([]byte(`{"2":"BwAAAA=="}`)); err != nil {
		t.Fatal(err)
	}
	if one.Id.Value != 7 {
		t.Fatalf("read %+v", one)
	}
	for _, text := range []string{
		`{"id":1,"2":"BwAAAA=="}`,
		`{"id":1,"id":2}`,
		`{"2":"BwAA"}`,
		`{"9":"AA==","9":"AA=="}`,
	} {
		if err := one.UnmarshalJSON([]byte(text)); err == nil {
			t.Errorf("read %s", text)
		}
	}
}
