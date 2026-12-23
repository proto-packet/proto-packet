package tests

import (
	"bufio"
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// vector is a line of the test vectors: a value of a type, as JSON and as hex.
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

// TestVectorsJSONArray checks that the JSON of each vector of a struct reads as an array of its
// fields too, like Rust reads it.
func TestVectorsJSONArray(t *testing.T) {
	structs := 0
	for i, v := range readVectors(t) {
		if formsOf[v.Type].newMut == nil {
			continue
		}
		structs++
		c := codecs[v.Type]
		b := unhex(t, v.Hex)
		decoded, err := c.unmarshal(b)
		if err != nil {
			t.Errorf("line %d: decode %s %s: %v", i+1, v.Type, v.Hex, err)
			continue
		}
		text := jsonArray(t, decoded, v.JSON)
		read, err := c.unmarshalJSON([]byte(text))
		if err != nil {
			t.Errorf("line %d: read %s %s: %v", i+1, v.Type, text, err)
			continue
		}
		if encoded := encode(t, read); !bytes.Equal(encoded, b) {
			t.Errorf("line %d: %s from %s\n got: %x\nwant: %s", i+1, v.Type, text, encoded, v.Hex)
		}
	}
	if structs == 0 {
		t.Fatal("no vectors of structs")
	}
}

// jsonArray gets the JSON of the struct as an array of its fields, from the object of its fields.
//   - An absent field is null, or an empty array when its type is optional.
//   - A present field of an optional type is in an array.
func jsonArray(t *testing.T, v value, object string) string {
	t.Helper()
	values := objectValues(t, object)
	fields := reflect.ValueOf(v).Elem()
	elements := make([]string, fields.NumField())
	for i := range elements {
		field := fields.Field(i)
		nested := isOption(field.Type()) && isOption(field.Type().Field(0).Type)
		switch {
		case isAbsent(field) && nested:
			elements[i] = "[]"
		case isAbsent(field):
			elements[i] = "null"
		case len(values) == 0:
			t.Fatalf("no value of field %d in %s", i, object)
		case nested:
			elements[i], values = "["+values[0]+"]", values[1:]
		default:
			elements[i], values = values[0], values[1:]
		}
	}
	return "[" + strings.Join(elements, ",") + "]"
}

// objectValues gets the values of the entries of the JSON object, in their order.
func objectValues(t *testing.T, object string) []string {
	t.Helper()
	decoder := json.NewDecoder(strings.NewReader(object))
	if _, err := decoder.Token(); err != nil {
		t.Fatal(err)
	}
	var values []string
	for decoder.More() {
		if _, err := decoder.Token(); err != nil {
			t.Fatal(err)
		}
		var value json.RawMessage
		if err := decoder.Decode(&value); err != nil {
			t.Fatal(err)
		}
		values = append(values, string(value))
	}
	return values
}

// isOption checks if the type is a protopacket.Option.
func isOption(typ reflect.Type) bool {
	option := reflect.TypeFor[protopacket.Option[bool]]()
	return typ.Kind() == reflect.Struct && typ.PkgPath() == option.PkgPath() &&
		strings.HasPrefix(typ.Name(), "Option[")
}

// isAbsent checks if the field is an absent optional field: an option without its value, or nil.
func isAbsent(field reflect.Value) bool {
	switch {
	case isOption(field.Type()):
		return !field.FieldByName("Valid").Bool()
	case field.Kind() == reflect.Pointer || field.Kind() == reflect.Interface:
		return field.IsNil()
	default:
		return false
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
