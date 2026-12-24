package tests

import (
	"bytes"
	"errors"
	"strings"
	"sync"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/messages/collections"
)

// The checks of the buffers that are kept between calls, which are at most 64 KiB.

// texts gets a message with a list of the texts.
func texts(texts ...string) *collections.Collections {
	return &collections.Collections{Two: protopacket.Some(texts)}
}

// checkMarshaled checks that the bytes and the JSON are the ones of the message with the text.
func checkMarshaled(t *testing.T, encoded, json []byte, text string) {
	t.Helper()
	// a message with the bit of the tag 2, and a list of one element
	expected := append([]byte{0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0}, text...)
	if !bytes.Equal(encoded, expected) {
		t.Errorf("%d bytes of %.10q: %.40x", len(text), text, encoded)
	}
	if string(json) != `{"two":["`+text+`"]}` {
		t.Errorf("JSON of %d bytes of %.10q: %.40s", len(text), text, json)
	}
}

// marshal gets the bytes and the JSON of the message.
func marshal(t *testing.T, v *collections.Collections) (encoded, json []byte) {
	t.Helper()
	json, err := v.MarshalJSON()
	if err != nil {
		t.Fatal(err)
	}
	return encode(t, v), json
}

// TestMarshalOwnedBytes checks that the bytes of a call are left as they are by the calls after it.
func TestMarshalOwnedBytes(t *testing.T) {
	sizes := []int{0, 3, 1_000, 65_000, 65_522, 65_523, 2, 70_000, 500_000, 4, 65_536, 90_000, 1}
	var values []string
	var encoded, json [][]byte
	for i, size := range sizes {
		value := strings.Repeat(string(rune('a'+i)), size)
		b, j := marshal(t, texts(value))
		values, encoded, json = append(values, value), append(encoded, b), append(json, j)
	}
	for i, value := range values {
		checkMarshaled(t, encoded[i], json[i], value)
	}

	// a caller can write to its bytes, and append to them
	first, _ := marshal(t, texts("first"))
	for i := range first[:cap(first)] {
		first[:cap(first)][i] = 0xFF
	}
	b, j := marshal(t, texts("second"))
	checkMarshaled(t, b, j, "second")
}

// TestMarshalNested checks a builder with a function that makes calls of its own.
func TestMarshalNested(t *testing.T) {
	names := []string{"a", "bc", strings.Repeat("d", 70_000), "e"}
	builder := collections.CollectionsBuilder{
		Two: protopacket.Some(protopacket.MapList(names, func(name string) string {
			b, j := marshal(t, texts(name))
			checkMarshaled(t, b, j, name)
			return name
		})),
	}
	checkBuilder(t, &builder, texts(names...))
}

// TestMarshalFailures checks the calls after one that fails, or that a function of a builder ends.
func TestMarshalFailures(t *testing.T) {
	invalid := texts("valid", "\xFF")
	for range 3 {
		if b, err := invalid.MarshalBinary(); !errors.Is(err, protopacket.ErrInvalidUTF8) || b != nil {
			t.Errorf("invalid: %x, %v", b, err)
		}
		if b, err := invalid.MarshalJSON(); !errors.Is(err, protopacket.ErrInvalidUTF8) || b != nil {
			t.Errorf("invalid JSON: %s, %v", b, err)
		}
		before := []byte("before")
		if b, err := invalid.AppendBinary(before); err == nil || string(b) != "before" {
			t.Errorf("append invalid: %x, %v", b, err)
		}
		func() {
			defer func() {
				if recover() != "stop" {
					t.Error("expected the panic of the function")
				}
			}()
			builder := collections.CollectionsBuilder{
				Two: protopacket.Some(protopacket.MapList([]int{1}, func(int) string { panic("stop") })),
			}
			_, _ = builder.MarshalBinary()
		}()
		b, j := marshal(t, texts("valid"))
		checkMarshaled(t, b, j, "valid")
	}
}

// TestMarshalConcurrently checks calls from many goroutines.
func TestMarshalConcurrently(t *testing.T) {
	var group sync.WaitGroup
	for i := range 8 {
		group.Add(1)
		go func() {
			defer group.Done()
			letter := string(rune('a' + i))
			for size := range 300 {
				value := strings.Repeat(letter, size*i*40)
				encoded, err := texts(value).MarshalBinary()
				json, jsonErr := texts(value).MarshalJSON()
				if err != nil || jsonErr != nil {
					t.Error(err, jsonErr)
				}
				checkMarshaled(t, encoded, json, value)
			}
		}()
	}
	group.Wait()
}

// TestMarshalAllocations checks that a call doesn't grow a buffer of its own, which takes 8 allocations.
//
//   - A call allocates once, but the race detector drops some of the buffers.
func TestMarshalAllocations(t *testing.T) {
	value := texts("one", "two", strings.Repeat("three", 100))
	calls := map[string]func(){
		"MarshalBinary":  func() { _, _ = value.MarshalBinary() },
		"MarshalJSON":    func() { _, _ = value.MarshalJSON() },
		"CompareEncoded": func() { protopacket.CompareEncoded(value, value) },
	}
	for name, call := range calls {
		if allocations := testing.AllocsPerRun(1_000, call); allocations > 3 {
			t.Errorf("%s: %v allocations", name, allocations)
		}
	}
}

// TestCompareEncoded checks the order of values by their encoded bytes.
func TestCompareEncoded(t *testing.T) {
	long := strings.Repeat("a", 70_000)
	invalid := texts("\xFF")
	tests := []struct {
		a, b     protopacket.Encodable
		compared int
	}{
		{texts("a"), texts("a"), 0},
		{texts("a"), texts("b"), -1},
		{texts("b"), texts("a"), 1},
		{texts(long + "a"), texts(long + "b"), -1},
		{texts("a"), texts(long), -1},
		// a value that can't be encoded is before any other
		{invalid, texts(""), -1},
		{texts(""), invalid, 1},
		{nil, texts(""), -1},
		{invalid, nil, 0},
	}
	for i, test := range tests {
		if compared := protopacket.CompareEncoded(test.a, test.b); compared != test.compared {
			t.Errorf("%d: %d", i, compared)
		}
	}
}
