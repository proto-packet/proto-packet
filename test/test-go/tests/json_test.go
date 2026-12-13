package tests

import (
	"math"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/fields"
)

// TestJSONIntegers checks that the integers a parser could read as floats are text.
//
// They are also read as numbers.
func TestJSONIntegers(t *testing.T) {
	ints := fields.IntegerFields{
		Four: math.MaxUint64,
		Five: protopacket.Uint128{Hi: math.MaxUint64, Lo: math.MaxUint64},
		Nine: math.MinInt64,
		Ten:  protopacket.Int128{Hi: math.MinInt64},
	}
	text := toJSON(t, &ints)
	want := `{"one":0,"two":0,"three":0,"four":"18446744073709551615",` +
		`"five":"340282366920938463463374607431768211455","six":0,"seven":0,"eight":0,` +
		`"nine":"-9223372036854775808","ten":"-170141183460469231731687303715884105728"}`
	if text != want {
		t.Fatalf("JSON %s", text)
	}
	var read fields.IntegerFields
	if err := read.UnmarshalJSON([]byte(text)); err != nil || read != ints {
		t.Fatalf("read %+v: %v", read, err)
	}
	numbers := `{"one":255,"two":0,"three":0,"four":18446744073709551615,"five":"01",` +
		`"six":-128,"seven":0,"eight":0,"nine":-1,"ten":-2}`
	if err := read.UnmarshalJSON([]byte(numbers)); err != nil {
		t.Fatal(err)
	}
	if read.One != 255 || read.Four != math.MaxUint64 || read.Five.Lo != 1 || read.Nine != -1 {
		t.Fatalf("read %+v", read)
	}
	rest := `"two":0,"three":0,"four":0,"five":0,"six":0,"seven":0,"eight":0,"nine":0,"ten":0}`
	for _, field := range []string{
		`"one":256`, `"one":-0`, `"one":1.0`, `"one":"1"`, `"six":-129`, `"four":-1`,
	} {
		text := `{` + field + `,` + rest
		if err := read.UnmarshalJSON([]byte(text)); err == nil {
			t.Errorf("read %s", field)
		}
	}
	plusText := `{"one":0,"two":0,"three":0,"four":0,"five":"+01","six":0,"seven":0,"eight":0,"nine":0,"ten":0}`
	if err := read.UnmarshalJSON([]byte(plusText)); err == nil {
		t.Errorf("read leading plus in u128")
	}
}

// TestJSONFloats checks the text of floats, which is the shortest that reads back the same.
func TestJSONFloats(t *testing.T) {
	for _, c := range []struct {
		one  float32
		two  float64
		want string
	}{
		{1, 0.1, `{"one":1.0,"two":0.1}`},
		{1e16, 1e16, `{"one":1e+16,"two":1e+16}`},
		{float32(math.NaN()), math.Inf(-1), `{"one":"NaN","two":"-Infinity"}`},
		{1.5e-7, 5e-324, `{"one":1.5e-7,"two":5e-324}`},
	} {
		floats := fields.FloatFields{One: c.one, Two: c.two}
		if text := toJSON(t, &floats); text != c.want {
			t.Errorf("JSON %s, want %s", text, c.want)
		}
	}
	var read fields.FloatFields
	if err := read.UnmarshalJSON([]byte(`{"one":3.4028236e38,"two":0}`)); err == nil {
		t.Error("read an f32 too large")
	}
	err := read.UnmarshalJSON([]byte(`{"one":16777217,"two":-0.0}`))
	if err != nil || read.One != 16777216 {
		t.Errorf("read %+v: %v", read, err)
	}
}

// TestJSONText checks the forms of JSON that aren't a value of the type.
func TestJSONText(t *testing.T) {
	var general fields.GeneralFields
	for _, text := range []string{
		``,
		`{"one":true,"two":"00000000-0000-0000-0000-000000000000","three":"a","four":"b"} x`,
		`{"one":true,"two":"00000000-0000-0000-0000-000000000000","three":"ab","four":"b"}`,
		`{"one":true,"two":"00000000-0000-0000-0000-000000000000","three":"a"}`,
		`{"one":true,"two":"00000000-0000-0000-0000-000000000000","three":"a","four":"\ud800"}`,
		`{"one":true,"two":"00000000-0000-0000-0000-000000000000","three":"a","four":"b",}`,
	} {
		if err := general.UnmarshalJSON([]byte(text)); err == nil {
			t.Errorf("read %s", text)
		}
	}
	text := `{"one":true,"two":"00000000-0000-0000-0000-000000000001","three":"é","four":"\"\\\/\n"}`
	if err := general.UnmarshalJSON([]byte(text)); err != nil {
		t.Fatal(err)
	}
	if general.Three != 'é' || general.Four != "\"\\/\n" || general.Two[15] != 1 {
		t.Fatalf("read %+v", general)
	}
	want := `{"one":true,"two":"00000000-0000-0000-0000-000000000001","three":"é",` +
		`"four":"\"\\/\n"}`
	if text := toJSON(t, &general); text != want {
		t.Fatalf("JSON %s", text)
	}
}
