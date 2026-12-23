package tests

import (
	"bytes"
	"encoding/hex"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// value is a struct, a message or a variant.
type value interface {
	protopacket.Encodable
	protopacket.JSONEncoder
}

// codec decodes the values of a type from binary and from JSON.
type codec struct {
	// unmarshal decodes a value from its exact bytes.
	unmarshal func(data []byte) (value, error)

	// unmarshalJSON reads a value from JSON.
	unmarshalJSON func(data []byte) (value, error)
}

// packet gets the codec of a struct or a message.
func packet[T any, P interface {
	*T
	protopacket.Packet
}]() codec {
	return codec{
		unmarshal: func(data []byte) (value, error) {
			v := P(new(T))
			return v, protopacket.Unmarshal(data, v)
		},
		unmarshalJSON: func(data []byte) (value, error) {
			v := P(new(T))
			return v, protopacket.UnmarshalJSON(data, v)
		},
	}
}

// variant gets the codec of a variant, from its fns that decode it.
func variant[V protopacket.Variant](unmarshal, unmarshalJSON func(data []byte) (V, error)) codec {
	return codec{
		unmarshal: func(data []byte) (value, error) {
			return unmarshal(data)
		},
		unmarshalJSON: func(data []byte) (value, error) {
			return unmarshalJSON(data)
		},
	}
}

// encode encodes the value, and fails the test when it can't.
func encode(t *testing.T, v protopacket.Encodable) []byte {
	t.Helper()
	encoded, err := protopacket.Marshal(v)
	if err != nil {
		t.Fatalf("encode %#v: %v", v, err)
	}
	return encoded
}

// toJSON writes the value as JSON, and fails the test when it can't.
func toJSON(t *testing.T, v protopacket.JSONEncoder) string {
	t.Helper()
	text, err := protopacket.MarshalJSON(v)
	if err != nil {
		t.Fatalf("write JSON %#v: %v", v, err)
	}
	return string(text)
}

// unhex decodes the hex text, and fails the test when it can't.
func unhex(t *testing.T, text string) []byte {
	t.Helper()
	b, err := hex.DecodeString(text)
	if err != nil {
		t.Fatalf("hex %q: %v", text, err)
	}
	return b
}

// checkOneEncoding checks that every change to the bytes of a value is rejected.
//
// A change that isn't rejected is the one encoding of another value.
// A change is a flipped bit, a shorter encoding or a longer one.
func checkOneEncoding(t *testing.T, decode func(data []byte) (value, error), b []byte) {
	t.Helper()
	changes := make([][]byte, 0, 9*len(b)+1)
	for offset := range b {
		for bit := range 8 {
			changed := bytes.Clone(b)
			changed[offset] ^= 1 << bit
			changes = append(changes, changed)
		}
		changes = append(changes, bytes.Clone(b[:offset]))
	}
	changes = append(changes, append(bytes.Clone(b), 0))
	for _, changed := range changes {
		decoded, err := decode(changed)
		if err != nil {
			continue
		}
		encoded, err := protopacket.Marshal(decoded)
		if err != nil {
			t.Errorf("encode the decoding of %x: %v", changed, err)
		} else if !bytes.Equal(encoded, changed) {
			t.Errorf("decoded %x, encoded %x", changed, encoded)
		}
	}
}
