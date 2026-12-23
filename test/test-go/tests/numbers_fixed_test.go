package tests

import (
	"bytes"
	"encoding/binary"
	"errors"
	"math"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	fixed "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/fixed"
)

// price is a decimal of 10 digits with 2 after the point.
type price = protopacket.Fixed64[protopacket.D10, protopacket.D2]

// priceOf creates the price of the text.
func priceOf(t *testing.T, text string) price {
	t.Helper()
	v, ok := protopacket.ParseFixed64[protopacket.D10, protopacket.D2](text)
	if !ok {
		t.Fatalf("price %q", text)
	}
	return v
}

// int128Of creates the i128 of the decimal text.
func int128Of(t *testing.T, text string) protopacket.Int128 {
	t.Helper()
	v, ok := protopacket.ParseInt128(text)
	if !ok {
		t.Fatalf("i128 %q", text)
	}
	return v
}

// max38 is the largest scaled integer of 38 digits.
var max38 = strings.Repeat("9", 38)

// TestFixed checks the range, the order and the text of a decimal.
func TestFixed(t *testing.T) {
	// a decimal is a scaled integer of at most P digits
	if v, ok := protopacket.Fixed64Of[protopacket.D10, protopacket.D2](1250); !ok || v.Scaled() != 1250 || v.Float64() != 12.5 {
		t.Errorf("1250: %v", v)
	}
	if v, ok := protopacket.Fixed64Of[protopacket.D10, protopacket.D2](-9_999_999_999); !ok || v != priceOf(t, "-99999999.99") {
		t.Errorf("-9999999999: %v", v)
	}
	if _, ok := protopacket.Fixed64Of[protopacket.D10, protopacket.D2](10_000_000_000); ok {
		t.Error("created 10000000000")
	}
	for _, text := range []string{"1" + strings.Repeat("0", 38), "-1" + strings.Repeat("0", 38)} {
		if _, ok := protopacket.Fixed128Of[protopacket.D38, protopacket.D10](int128Of(t, text)); ok {
			t.Errorf("created %s", text)
		}
	}
	if _, ok := protopacket.Fixed64Of[protopacket.D19, protopacket.D2](0); ok {
		t.Error("created a fixed<19, 2> of an i64")
	}
	if _, ok := protopacket.Fixed64Of[protopacket.D2, protopacket.D3](0); ok {
		t.Error("created a fixed<2, 3>")
	}

	// it is ordered by number
	for _, c := range [][2]string{{"-1.00", "-0.99"}, {"-0.01", "0"}, {"0.99", "1"}} {
		if priceOf(t, c[0]).Compare(priceOf(t, c[1])) >= 0 {
			t.Errorf("%s isn't less than %s", c[0], c[1])
		}
	}

	// the text has exactly S digits after the point, and one 0 before it at least
	for _, c := range []struct {
		scaled int64
		text   string
	}{
		{0, "0.00"}, {1250, "12.50"}, {-5, "-0.05"}, {-100, "-1.00"},
		{9_999_999_999, "99999999.99"}, {-9_999_999_999, "-99999999.99"},
	} {
		value, _ := protopacket.Fixed64Of[protopacket.D10, protopacket.D2](c.scaled)
		if value.String() != c.text || priceOf(t, c.text) != value {
			t.Errorf("%d: got %s, want %s", c.scaled, value, c.text)
		}
	}
	if v, _ := protopacket.Fixed64Of[protopacket.D5, protopacket.D0](-12); v.String() != "-12" {
		t.Errorf("-12: %s", v)
	}
	if v, _ := protopacket.Fixed128Of[protopacket.D38, protopacket.D38](int128Of(t, "-"+max38)); v.String() != "-0."+max38 {
		t.Errorf("-0.%s: %s", max38, v)
	}
	if v, _ := protopacket.Fixed128Of[protopacket.D38, protopacket.D0](int128Of(t, max38)); v.String() != max38 {
		t.Errorf("%s: %s", max38, v)
	}

	// fewer digits after the point are read too, and no rounding is done
	for _, c := range []struct {
		text   string
		scaled int64
		ok     bool
	}{
		{"12", 1200, true}, {"12.5", 1250, true}, {"-0", 0, true}, {"-0.00", 0, true}, {"007.10", 710, true},
		{"12.505", 0, false}, {"100000000", 0, false}, {"", 0, false}, {"-", 0, false}, {"12.", 0, false},
		{".5", 0, false}, {"+1", 0, false}, {"1e2", 0, false}, {" 1", 0, false}, {"1-", 0, false}, {"1.2.3", 0, false},
	} {
		v, ok := protopacket.ParseFixed64[protopacket.D10, protopacket.D2](c.text)
		if ok != c.ok || v.Scaled() != c.scaled {
			t.Errorf("%q: got %d %v", c.text, v.Scaled(), ok)
		}
	}
	if _, ok := protopacket.ParseFixed64[protopacket.D5, protopacket.D0]("1.5"); ok {
		t.Error("parsed 1.5 with no digits after the point")
	}
	if v, ok := protopacket.ParseFixed128[protopacket.D20, protopacket.D5]("-1.00001"); !ok || v.Scaled() != protopacket.Int128From(-100_001) {
		t.Errorf("-1.00001: %v", v)
	}
}

// TestFixedEncoding checks that a decimal is its little-endian scaled integer, of at most P digits.
func TestFixedEncoding(t *testing.T) {
	// a decimal of at most 18 digits is an i64, and of more an i128
	small := encode(t, &fixed.FixedCaseSmall{Value: priceOf(t, "12.50")})
	if want := binary.LittleEndian.AppendUint64([]byte{1, 0}, 1250); !bytes.Equal(small, want) {
		t.Errorf("small % x", small)
	}
	large, _ := protopacket.Fixed128Of[protopacket.D38, protopacket.D10](protopacket.Int128From(-10_000_000_000))
	b := encode(t, &fixed.FixedCaseLarge{Value: large})
	if want := append([]byte{2, 0}, int128Bytes(t, "-10000000000")...); !bytes.Equal(b, want) {
		t.Errorf("large % x", b)
	}

	// a scaled integer of more than P digits is rejected wherever it is
	one := binary.LittleEndian.AppendUint64(nil, 100)
	for _, scaled := range []int64{10_000_000_000, -10_000_000_000, math.MinInt64} {
		bad := binary.LittleEndian.AppendUint64(nil, uint64(scaled))
		if _, err := fixed.NewPricesRef(append(append([]byte(nil), one...), bad...)); !errors.Is(err, protopacket.ErrInvalidFixed) {
			t.Errorf("prices %d: %v", scaled, err)
		}
		if _, err := fixed.UnmarshalFixedCase(append([]byte{1, 0}, bad...)); !errors.Is(err, protopacket.ErrInvalidFixed) {
			t.Errorf("case %d: %v", scaled, err)
		}
	}

	// the fields of a struct
	b = encode(t, &fixed.FixedFields{})
	for _, c := range []struct {
		offset int
		bad    []byte
	}{
		{0, binary.LittleEndian.AppendUint64(nil, 1_000_000_000_000_000_000)},
		{8, int128Bytes(t, "1"+strings.Repeat("0", 19))},
		{24, int128Bytes(t, "1"+strings.Repeat("0", 38))},
		{40, binary.LittleEndian.AppendUint64(nil, 10)},
	} {
		invalid := append([]byte(nil), b...)
		copy(invalid[c.offset:], c.bad)
		if _, err := fixed.NewFixedFieldsRef(invalid); !errors.Is(err, protopacket.ErrInvalidFixed) {
			t.Errorf("offset %d: %v", c.offset, err)
		}
		value := fixed.FixedFields{}
		if err := value.UnmarshalBinary(invalid); !errors.Is(err, protopacket.ErrInvalidFixed) {
			t.Errorf("decoded offset %d: %v", c.offset, err)
		}
	}
}

// int128Bytes gets the little-endian bytes of the i128 of the decimal text.
func int128Bytes(t *testing.T, text string) []byte {
	t.Helper()
	v := int128Of(t, text)
	return binary.LittleEndian.AppendUint64(binary.LittleEndian.AppendUint64(nil, v.Lo), uint64(v.Hi))
}

// TestFixedJSON checks that a decimal is its text, and is a text key.
func TestFixedJSON(t *testing.T) {
	two, _ := protopacket.Fixed128Of[protopacket.D38, protopacket.D0](int128Of(t, max38))
	message := fixed.FixedMessage{
		One:   protopacket.Some(priceOf(t, "-0.5")),
		Two:   protopacket.Some(two),
		Three: protopacket.Some(map[price]string{priceOf(t, "2"): "two", priceOf(t, "-2"): "minus two"}),
	}
	want := `{"one":"-0.50","two":"` + max38 + `","three":{"-2.00":"minus two","2.00":"two"}}`
	if text := toJSON(t, &message); text != want {
		t.Errorf("got %s", text)
	}
	var read fixed.FixedMessage
	if err := read.UnmarshalJSON([]byte(want)); err != nil || !bytes.Equal(encode(t, &read), encode(t, &message)) {
		t.Errorf("read %s: %v", want, err)
	}

	// shorter text and an integer are read, and a float number or more digits aren't
	for _, c := range [][2]string{{`"7.5"`, "7.50"}, {"-7", "-7.00"}} {
		var value fixed.FixedMessage
		if err := value.UnmarshalJSON([]byte(`{"one":` + c[0] + `}`)); err != nil || value.One.Value != priceOf(t, c[1]) {
			t.Errorf("%s: %v %v", c[0], value.One.Value, err)
		}
	}
	for _, bad := range []string{`"7.555"`, "7.5", `"1000000000"`, "10000000000", `"x"`, "1e2"} {
		var value fixed.FixedMessage
		if err := value.UnmarshalJSON([]byte(`{"one":` + bad + `}`)); err == nil {
			t.Errorf("read %s", bad)
		}
	}
	for _, bad := range []string{`{"three":{"2.001":"x"}}`, `{"three":{"x":"x"}}`} {
		var value fixed.FixedMessage
		if err := value.UnmarshalJSON([]byte(bad)); err == nil {
			t.Errorf("read %s", bad)
		}
	}
}
