package tests

import (
	"bufio"
	"encoding/json"
	"errors"
	"os"
	"reflect"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// invalid is a line of the invalid vectors: bytes of a type that fail to decode with the error.
type invalid struct {
	Type  string `json:"type"`
	Hex   string `json:"hex"`
	Error string `json:"error"`
}

// invalidErrors has the error of each name of the invalid vectors.
var invalidErrors = map[string]error{
	"InvalidFloat":  protopacket.ErrInvalidFloat,
	"InvalidFixed":  protopacket.ErrInvalidFixed,
	"InvalidBigInt": protopacket.ErrInvalidBigInt,
}

// readInvalid reads the invalid vectors that every language shares.
func readInvalid(t *testing.T) []invalid {
	t.Helper()
	file, err := os.Open("../../vectors/invalid.jsonl")
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	var vectors []invalid
	scanner := bufio.NewScanner(file)
	for scanner.Scan() {
		var v invalid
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

// TestInvalid checks that the bytes of each invalid vector fail to decode, to a ref and to a buf,
// with its error.
func TestInvalid(t *testing.T) {
	vectors := readInvalid(t)
	if len(vectors) == 0 {
		t.Fatal("no invalid vectors")
	}
	for i, v := range vectors {
		want, ok := invalidErrors[v.Error]
		c, hasCodec := codecs[v.Type]
		f, hasForms := formsOf[v.Type]
		if !ok || !hasCodec || !hasForms {
			t.Errorf("line %d: no error %s or no type %s", i+1, v.Error, v.Type)
			continue
		}
		b := unhex(t, v.Hex)
		if _, err := c.unmarshal(b); !errors.Is(err, want) {
			t.Errorf("line %d: decode %s %s: got %v, want %v", i+1, v.Type, v.Hex, err, want)
		}
		for _, fn := range []any{f.newRef, f.newBuf} {
			if err := errorOf(call(fn, reflect.ValueOf(b))[1]); !errors.Is(err, want) {
				t.Errorf("line %d: check %s %s: got %v, want %v", i+1, v.Type, v.Hex, err, want)
			}
		}
	}
}
