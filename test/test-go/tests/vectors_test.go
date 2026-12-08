package tests

import (
	"bufio"
	"bytes"
	"encoding/json"
	"os"
	"testing"
)

// vector is a line of the test vectors: a value of a type, as JSON & as hex.
type vector struct {
	Type string `json:"type"`
	JSON string `json:"json"`
	Hex  string `json:"hex"`
}

// readVectors reads the test vectors that every language shares.
func readVectors(t *testing.T) []vector {
	t.Helper()
	file, err := os.Open("../../vectors/encodings.jsonl")
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	var vectors []vector
	scanner := bufio.NewScanner(file)
	scanner.Buffer(nil, 1<<20)
	for scanner.Scan() {
		var v vector
		if err := json.Unmarshal(scanner.Bytes(), &v); err != nil {
			t.Fatal(err)
		}
		vectors = append(vectors, v)
	}
	if err := scanner.Err(); err != nil {
		t.Fatal(err)
	}
	return vectors
}

// TestVectors checks each vector of the types.
//   - Its bytes decode to a value with its JSON, which encodes back to the bytes.
//   - Its JSON reads to a value with its bytes.
func TestVectors(t *testing.T) {
	vectors := readVectors(t)
	if len(vectors) == 0 {
		t.Fatal("no vectors")
	}
	for i, v := range vectors {
		c, ok := codecs[v.Type]
		if !ok {
			t.Errorf("line %d: no codec of %s", i+1, v.Type)
			continue
		}
		b := unhex(t, v.Hex)
		decoded, err := c.unmarshal(b)
		if err != nil {
			t.Errorf("line %d: decode %s %s: %v", i+1, v.Type, v.Hex, err)
			continue
		}
		if text := toJSON(t, decoded); text != v.JSON {
			t.Errorf("line %d: %s JSON\n got: %s\nwant: %s", i+1, v.Type, text, v.JSON)
		}
		if encoded := encode(t, decoded); !bytes.Equal(encoded, b) {
			t.Errorf("line %d: %s encode\n got: %x\nwant: %s", i+1, v.Type, encoded, v.Hex)
		}
		read, err := c.unmarshalJSON([]byte(v.JSON))
		if err != nil {
			t.Errorf("line %d: read %s %s: %v", i+1, v.Type, v.JSON, err)
			continue
		}
		if encoded := encode(t, read); !bytes.Equal(encoded, b) {
			t.Errorf("line %d: %s from JSON\n got: %x\nwant: %s", i+1, v.Type, encoded, v.Hex)
		}
	}
}

// TestOneEncoding checks that each change to the bytes of a vector is rejected.
//
// A change that isn't rejected is the one encoding of another value.
func TestOneEncoding(t *testing.T) {
	for i, v := range readVectors(t) {
		if c, ok := codecs[v.Type]; ok {
			t.Run(v.Type, func(t *testing.T) {
				checkOneEncoding(t, c.unmarshal, unhex(t, v.Hex))
			})
		} else {
			t.Errorf("line %d: no codec of %s", i+1, v.Type)
		}
	}
}
