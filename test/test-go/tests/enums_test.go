package tests

import (
	"errors"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/enums/colors"
	enumFields "github.com/proto-packet/proto-packet/test/test-go/schema/enums/fields"
)

// TestEnumNames checks the names and the tag numbers as text.
func TestEnumNames(t *testing.T) {
	if colors.ColorRed.String() != "Red" || colors.Color(9).String() != "9" {
		t.Fatal(colors.ColorRed.String(), colors.Color(9).String())
	}
	names := map[string]colors.Color{"Green": colors.ColorGreen, "9": 9, "3": colors.ColorBlue}
	for text, want := range names {
		if got, ok := colors.ParseColor(text); !ok || got != want {
			t.Errorf("%s: got %v", text, got)
		}
	}
	for _, text := range []string{"Yellow", "red", "09", "0", "65536", ""} {
		if got, ok := colors.ParseColor(text); ok {
			t.Errorf("%s: got %v", text, got)
		}
	}
}

// TestEnumUnknownTags checks that a tag number the schema doesn't have is kept.
//
// The tag 0 is never a case.
func TestEnumUnknownTags(t *testing.T) {
	fields := enumFields.EnumFields{One: 9, Four: colors.LevelMax}
	b := encode(t, &fields)
	var decoded enumFields.EnumFields
	if err := decoded.UnmarshalBinary(b); err != nil || decoded.One != 9 {
		t.Fatalf("decoded %+v: %v", decoded, err)
	}
	text := toJSON(t, &fields)
	if want := `{"one":9,"three":0,"four":"Max"}`; text != want {
		t.Fatalf("JSON %s, want %s", text, want)
	}
	var read enumFields.EnumFields
	err := read.UnmarshalJSON([]byte(`{"one":"9","three":0,"four":65535}`))
	if err != nil || read != fields {
		t.Fatalf("read %+v: %v", read, err)
	}
	for _, text := range []string{
		`{"one":0,"three":0,"four":1}`,
		`{"one":"Yellow","three":0,"four":1}`,
	} {
		if err := read.UnmarshalJSON([]byte(text)); err == nil {
			t.Errorf("read %s", text)
		}
	}
	b[0], b[1] = 0, 0
	if err := decoded.UnmarshalBinary(b); !errors.Is(err, protopacket.ErrInvalidEnum) {
		t.Fatalf("decoded the tag 0: %v", err)
	}
}

// TestEnumJSON checks a case on its own as JSON.
func TestEnumJSON(t *testing.T) {
	text, err := colors.ColorBlue.MarshalJSON()
	if err != nil || string(text) != `"Blue"` {
		t.Fatalf("got %s: %v", text, err)
	}
	var c colors.Color
	if err := c.UnmarshalJSON([]byte(`"Green"`)); err != nil || c != colors.ColorGreen {
		t.Fatalf("got %v: %v", c, err)
	}
	if _, err := colors.Color(0).MarshalJSON(); err == nil {
		t.Fatal("wrote the tag 0")
	}
}
