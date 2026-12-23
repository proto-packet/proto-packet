package tests

import (
	"bytes"
	"errors"
	"math/big"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	bigInts "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/big_ints"
)

// bigInt creates the integer of the decimal text.
func bigInt(t *testing.T, text string) protopacket.BigInt {
	t.Helper()
	v, ok := protopacket.ParseBigInt(text)
	if !ok {
		t.Fatalf("bigint %q", text)
	}
	return v
}

// TestBigIntEncoding checks that a bigint is its fewest little-endian two's complement bytes.
func TestBigIntEncoding(t *testing.T) {
	for _, c := range []struct {
		text string
		hex  string
	}{
		{"0", ""},
		{"1", "01"},
		{"-1", "ff"},
		{"127", "7f"},
		{"128", "8000"},
		{"-128", "80"},
		{"-129", "7fff"},
		{"255", "ff00"},
		{"256", "0001"},
		{"-256", "00ff"},
		{"-9223372036854775808", "0000000000000080"},
		{"18446744073709551615", "ffffffffffffffff00"},
	} {
		value := bigInts.BigIntCaseValue{Value: bigInt(t, c.text)}
		b := encode(t, &value)
		if want := append([]byte{1, 0}, unhex(t, c.hex)...); !bytes.Equal(b, want) {
			t.Errorf("%s: got % x", c.text, b)
		}
		decoded, err := bigInts.UnmarshalBigIntCase(b)
		if err != nil || decoded.(*bigInts.BigIntCaseValue).Value.Cmp(value.Value) != 0 {
			t.Errorf("%s: decoded %v %v", c.text, decoded, err)
		}
		ref, err := bigInts.NewBigIntCaseRef(b)
		if err != nil {
			t.Fatalf("%s: %v", c.text, err)
		}
		if v, ok := ref.Value_(); !ok || v.Cmp(value.Value) != 0 {
			t.Errorf("%s: viewed %v", c.text, v)
		}
	}

	// nil is 0
	if b := encode(t, &bigInts.BigIntCaseValue{}); !bytes.Equal(b, []byte{1, 0}) {
		t.Errorf("nil: got % x", b)
	}

	// more bytes than the fewest are rejected wherever they are
	for _, hex := range []string{"00", "7f00", "ffff", "80ff", "010000", "0000"} {
		b := append([]byte{1, 0}, unhex(t, hex)...)
		if _, err := bigInts.NewBigIntCaseRef(b); !errors.Is(err, protopacket.ErrInvalidBigInt) {
			t.Errorf("%s: %v", hex, err)
		}
	}
	message := bigInts.BigIntMessage{One: protopacket.Some(big.NewInt(1))}
	b := encode(t, &message)
	b[len(b)-1] = 0
	if err := message.UnmarshalBinary(b); !errors.Is(err, protopacket.ErrInvalidBigInt) {
		t.Errorf("decoded % x: %v", b, err)
	}
}

// TestBigIntText checks the decimal text and the order of a bigint.
func TestBigIntText(t *testing.T) {
	for _, c := range [][2]string{
		{"0", "0"},
		{"-0", "0"},
		{"007", "7"},
		{"-129", "-129"},
		{"340282366920938463463374607431768211455", "340282366920938463463374607431768211455"},
		{"-170141183460469231731687303715884105728", "-170141183460469231731687303715884105728"},
		{"1000000000000000000000000000000000000000000000", "1000000000000000000000000000000000000000000000"},
	} {
		if text := bigInt(t, c[0]).String(); text != c[1] {
			t.Errorf("%s: got %s, want %s", c[0], text, c[1])
		}
	}
	for _, text := range []string{"", "-", "+1", "1.0", " 1", "1e3", "--1", "0x10", "1_000"} {
		if _, ok := protopacket.ParseBigInt(text); ok {
			t.Errorf("parsed %q", text)
		}
	}

	// it is ordered by number, and nil is 0
	ordered := []string{"-1000000000000000000000000000000", "-129", "-128", "-1", "0", "1", "127", "128", "255", "256", "1000000000000000000000000000000"}
	for i := 1; i < len(ordered); i++ {
		if protopacket.CompareBigInt(bigInt(t, ordered[i-1]), bigInt(t, ordered[i])) >= 0 {
			t.Errorf("%s isn't less than %s", ordered[i-1], ordered[i])
		}
	}
	if protopacket.CompareBigInt(nil, big.NewInt(0)) != 0 || protopacket.CompareBigInt(nil, big.NewInt(-1)) <= 0 || protopacket.CompareBigInt(big.NewInt(1), nil) <= 0 {
		t.Error("nil isn't 0")
	}
}

// TestBigIntJSON checks that a bigint is its decimal text, and is a text key.
func TestBigIntJSON(t *testing.T) {
	message := bigInts.BigIntMessage{
		One: protopacket.Some(big.NewInt(-129)),
		Two: protopacket.Some([]protopacket.BigInt{nil, bigInt(t, "340282366920938463463374607431768211455")}),
		Three: protopacket.Some([]protopacket.Entry[protopacket.BigInt, string]{
			{Key: big.NewInt(7), Value: "seven"},
			{Key: big.NewInt(-1), Value: "minus one"},
		}),
	}
	want := `{"one":"-129","two":["0","340282366920938463463374607431768211455"],"three":{"-1":"minus one","7":"seven"}}`
	if text := toJSON(t, &message); text != want {
		t.Errorf("got %s", text)
	}
	var read bigInts.BigIntMessage
	if err := read.UnmarshalJSON([]byte(want)); err != nil || !bytes.Equal(encode(t, &read), encode(t, &message)) {
		t.Errorf("read %s: %v", want, err)
	}

	// an integer number is read too
	for _, c := range [][2]string{{"-5", "-5"}, {"18446744073709551615", "18446744073709551615"}, {"-9223372036854775808", "-9223372036854775808"}} {
		var value bigInts.BigIntMessage
		if err := value.UnmarshalJSON([]byte(`{"one":` + c[0] + `}`)); err != nil || value.One.Value.String() != c[1] {
			t.Errorf("%s: %v %v", c[0], value.One.Value, err)
		}
	}
	for _, bad := range []string{`"1.5"`, `""`, "1.5", `"+1"`, "1e3", "-0"} {
		var value bigInts.BigIntMessage
		if err := value.UnmarshalJSON([]byte(`{"one":` + bad + `}`)); err == nil {
			t.Errorf("read %s", bad)
		}
	}
	for _, bad := range []string{`{"three":{"1.5":"x"}}`, `{"three":{"":"x"}}`, `{"three":{"1":"x","1":"y"}}`} {
		var value bigInts.BigIntMessage
		if err := value.UnmarshalJSON([]byte(bad)); err == nil {
			t.Errorf("read %s", bad)
		}
	}
}
