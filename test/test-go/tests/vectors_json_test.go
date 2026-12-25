package tests

import (
	"bufio"
	"encoding/hex"
	"encoding/json"
	"errors"
	"os"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// jsonVector is a line of the JSON vectors: a text that reads to the bytes, or that isn't read
// without them.
//
// Without a text, the bytes are of a value that has no JSON.
type jsonVector struct {
	Type string  `json:"type"`
	JSON *string `json:"json"`
	Hex  *string `json:"hex"`
}

// readJSONVectors reads the JSON vectors that every language shares.
func readJSONVectors(t *testing.T) []jsonVector {
	t.Helper()
	file, err := os.Open("../../vectors/json.jsonl")
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	var vectors []jsonVector
	scanner := bufio.NewScanner(file)
	for scanner.Scan() {
		var v jsonVector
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

// checkNoJSON checks that the value of the bytes is too large for JSON.
func checkNoJSON(t *testing.T, c codec, data []byte) {
	t.Helper()
	v, err := c.unmarshal(data)
	if err != nil {
		t.Fatal(err)
	}
	if text, err := protopacket.MarshalJSON(v); !errors.Is(err, protopacket.ErrTooLarge) {
		t.Errorf("% x: wrote %s: %v", data, text, err)
	}
}

// TestJSONVectors checks that the text of each JSON vector reads to its bytes, or isn't read.
func TestJSONVectors(t *testing.T) {
	vectors := readJSONVectors(t)
	if len(vectors) == 0 {
		t.Fatal("no JSON vectors")
	}
	for i, v := range vectors {
		c, ok := codecs[v.Type]
		if !ok {
			t.Errorf("line %d: no type %s", i+1, v.Type)
			continue
		}
		if v.JSON == nil {
			checkNoJSON(t, c, unhex(t, *v.Hex))
			continue
		}
		read, err := c.unmarshalJSON([]byte(*v.JSON))
		switch {
		case v.Hex == nil && err == nil:
			t.Errorf("line %d: %s was read from %s", i+1, v.Type, *v.JSON)
		case v.Hex != nil && err != nil:
			t.Errorf("line %d: %s wasn't read from %s: %v", i+1, v.Type, *v.JSON, err)
		case v.Hex != nil:
			if got := hex.EncodeToString(encode(t, read)); got != *v.Hex {
				t.Errorf("line %d: %s %s: got %s, want %s", i+1, v.Type, *v.JSON, got, *v.Hex)
			}
		}
	}
}
