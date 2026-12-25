// Package cases has the cases of the benchmarks, which are the datasets in the flavours of the schema.
package cases

import (
	"bytes"
	"fmt"
	"reflect"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/bench-go/model"
)

// Case is a dataset in a flavour of the schema, with each thing that is timed on it.
//
//   - Each method works on one whole value of the dataset. (ex: the whole log)
//   - The data is valid, so a method panics when it gets an error.
type Case interface {
	// Name gets the name of the case, which is the dataset and the flavour. (ex: "small/message")
	Name() string

	// Size gets the number of encoded bytes.
	Size() int

	// JSONSize gets the number of bytes of the JSON.
	JSONSize() int

	// Encode encodes the native value to new bytes.
	Encode() []byte

	// EncodeTo encodes the native value to bytes that are reused.
	EncodeTo() []byte

	// Decode decodes the bytes to a native value.
	Decode() protopacket.Packet

	// Validate validates the bytes, without reading the values.
	Validate()

	// ReadAll validates the bytes, and then reads every field of a ref into a checksum.
	ReadAll() uint64

	// ReadAllTrusted reads every field of a ref into a checksum, with no validation.
	ReadAllTrusted() uint64

	// ReadOne reads one field of a late element of a ref, with no validation.
	ReadOne() uint64

	// BuildNative builds the native value from the data, and encodes it to bytes that are reused.
	BuildNative() []byte

	// Build encodes the data with the generated builder, to bytes that are reused.
	Build() []byte

	// ToJSON writes the JSON of the native value.
	ToJSON() []byte

	// FromJSON reads a native value from the JSON.
	FromJSON() protopacket.Packet

	// Check checks that each method gives the values of the data.
	Check() error
}

// packet is a pointer to a native value of the type.
type packet[T any] interface {
	*T
	protopacket.Packet
}

// flavour is how the types of a flavour of the schema hold a dataset.
type flavour[D model.Dataset, T any, R ~[]byte] struct {
	// The name of the flavour, which is "message" or "struct".
	name string

	// Builds the native value of the data.
	native func(data D) T

	// Builds the builder of the data.
	builder func(data D) protopacket.Encodable

	// Validates the bytes, and gets the ref of them.
	ref func(b []byte) (R, error)

	// Reads every field of the ref into a checksum, in the order of the checksum of the data.
	sum func(r R) uint64

	// Reads the value of the ReadOne of the data.
	one func(r R) uint64
}

// typedCase is a case with the types of its flavour.
type typedCase[D model.Dataset, T any, P packet[T], R ~[]byte] struct {
	flavour flavour[D, T, R]
	data    D
	value   T
	bytes   []byte
	json    []byte
	buffer  []byte
}

// newCase creates the case of the data in the flavour.
func newCase[D model.Dataset, T any, P packet[T], R ~[]byte](data D, f flavour[D, T, R]) Case {
	c := &typedCase[D, T, P, R]{flavour: f, data: data, value: f.native(data)}
	c.bytes = c.Encode()
	c.json = c.ToJSON()
	return c
}

// Name gets the name of the case.
func (c *typedCase[D, T, P, R]) Name() string {
	return c.data.Title() + "/" + c.flavour.name
}

// Size gets the number of encoded bytes.
func (c *typedCase[D, T, P, R]) Size() int {
	return len(c.bytes)
}

// JSONSize gets the number of bytes of the JSON.
func (c *typedCase[D, T, P, R]) JSONSize() int {
	return len(c.json)
}

// Encode encodes the native value to new bytes.
func (c *typedCase[D, T, P, R]) Encode() []byte {
	return must(protopacket.Marshal(P(&c.value)))
}

// EncodeTo encodes the native value to bytes that are reused.
func (c *typedCase[D, T, P, R]) EncodeTo() []byte {
	return c.reuse(P(&c.value))
}

// Decode decodes the bytes to a native value.
func (c *typedCase[D, T, P, R]) Decode() protopacket.Packet {
	value := P(new(T))
	protopacket.Must(protopacket.Unmarshal(c.bytes, value))
	return value
}

// Validate validates the bytes, without reading the values.
func (c *typedCase[D, T, P, R]) Validate() {
	must(c.flavour.ref(c.bytes))
}

// ReadAll validates the bytes, and then reads every field of a ref into a checksum.
func (c *typedCase[D, T, P, R]) ReadAll() uint64 {
	return c.flavour.sum(must(c.flavour.ref(c.bytes)))
}

// ReadAllTrusted reads every field of a ref into a checksum, with no validation.
func (c *typedCase[D, T, P, R]) ReadAllTrusted() uint64 {
	return c.flavour.sum(R(c.bytes))
}

// ReadOne reads one field of a late element of a ref, with no validation.
func (c *typedCase[D, T, P, R]) ReadOne() uint64 {
	return c.flavour.one(R(c.bytes))
}

// BuildNative builds the native value from the data, and encodes it to bytes that are reused.
func (c *typedCase[D, T, P, R]) BuildNative() []byte {
	value := c.flavour.native(c.data)
	return c.reuse(P(&value))
}

// Build encodes the data with the generated builder, to bytes that are reused.
func (c *typedCase[D, T, P, R]) Build() []byte {
	return c.reuse(c.flavour.builder(c.data))
}

// ToJSON writes the JSON of the native value.
func (c *typedCase[D, T, P, R]) ToJSON() []byte {
	return must(protopacket.MarshalJSON(P(&c.value)))
}

// FromJSON reads a native value from the JSON.
func (c *typedCase[D, T, P, R]) FromJSON() protopacket.Packet {
	value := P(new(T))
	protopacket.Must(protopacket.UnmarshalJSON(c.json, value))
	return value
}

// Check checks that each method gives the values of the data.
func (c *typedCase[D, T, P, R]) Check() error {
	c.Validate()
	sum := c.data.Checksum()
	checks := []struct {
		method string
		right  bool
	}{
		{"Encode", bytes.Equal(c.Encode(), c.bytes)},
		{"EncodeTo", bytes.Equal(c.EncodeTo(), c.bytes)},
		{"Decode", reflect.DeepEqual(c.Decode(), protopacket.Packet(P(&c.value)))},
		{"ReadAll", c.ReadAll() == sum},
		{"ReadAllTrusted", c.ReadAllTrusted() == sum},
		{"ReadOne", c.ReadOne() == c.data.ReadOne()},
		{"BuildNative", bytes.Equal(c.BuildNative(), c.bytes)},
		{"Build", bytes.Equal(c.Build(), c.bytes)},
		{"ToJSON", bytes.Equal(c.ToJSON(), c.json)},
		{"FromJSON", reflect.DeepEqual(c.FromJSON(), protopacket.Packet(P(&c.value)))},
	}
	for _, check := range checks {
		if !check.right {
			return fmt.Errorf("%s: %s gives a wrong value", c.Name(), check.method)
		}
	}
	return nil
}

// reuse encodes the value to the buffer of the case.
func (c *typedCase[D, T, P, R]) reuse(value protopacket.Encodable) []byte {
	c.buffer = must(protopacket.AppendBinary(c.buffer[:0], value))
	return c.buffer
}

// must gets the value, and panics for an error.
func must[V any](value V, err error) V {
	protopacket.Must(err)
	return value
}
