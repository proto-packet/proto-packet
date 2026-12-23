package tests

import (
	"bytes"
	"math"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	probabilities "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/probabilities"
)

// TestProbabilities checks the conversions, the encoding and the JSON of a probability.
func TestProbabilities(t *testing.T) {
	// a probability is n / MAX, so 0 and 1 are exact
	if protopacket.Probability8(0).Float64() != 0 || protopacket.Probability8(255).Float64() != 1 {
		t.Error("0 & 1 aren't exact")
	}
	if protopacket.Probability32Of(1) != math.MaxUint32 || protopacket.Probability8(51).Float64() != 0.2 {
		t.Error("1 isn't every bit, or 51 isn't 0.2")
	}

	// the nearest probability, clamped to 0 and 1
	for _, c := range []struct {
		value float64
		bits  uint8
	}{
		{0, 0}, {1, 255}, {0.5, 128}, {0.2, 51}, {0.001, 0}, {0.002, 1}, {-0.5, 0}, {1.5, 255},
		{math.NaN(), 0}, {math.Inf(1), 255}, {math.Inf(-1), 0},
	} {
		if bits := protopacket.Probability8Of(c.value); uint8(bits) != c.bits {
			t.Errorf("%v: got %d, want %d", c.value, bits, c.bits)
		}
	}

	// every probability is read back from its f64
	for bits := range 1 << 16 {
		value := protopacket.Probability16(bits)
		if protopacket.Probability16Of(value.Float64()) != value {
			t.Errorf("%d", bits)
		}
	}
	for _, bits := range []uint32{0, 1, 2, math.MaxUint32 / 2, math.MaxUint32/2 + 1, math.MaxUint32 - 1, math.MaxUint32} {
		value := protopacket.Probability32(bits)
		if protopacket.Probability32Of(value.Float64()) != value {
			t.Errorf("%d", bits)
		}
	}

	// a probability is its little-endian bits
	b := encode(t, &probabilities.ProbabilityCaseThirtyTwo{Value: 0x0102_0304})
	if want := []byte{2, 0, 4, 3, 2, 1}; !bytes.Equal(b, want) {
		t.Errorf("got % x", b)
	}

	// a probability is its number, which is read back as the same probability
	message := probabilities.ProbabilityMessage{One: protopacket.Some(protopacket.Probability8(51)), Two: protopacket.Some(protopacket.Probability32(math.MaxUint32))}
	if text := toJSON(t, &message); text != `{"one":0.2,"two":1.0}` {
		t.Errorf("got %s", text)
	}
	third := protopacket.Probability32(math.MaxUint32 / 3)
	if text := writeJSON(t, func(w *protopacket.JSONWriter) { w.Float64(third.Float64()) }); text != "0.3333333333333333" {
		t.Errorf("got %s", text)
	}

	// a number from 0 to 1 is read as the nearest probability
	for _, c := range []struct {
		json string
		bits uint8
	}{{"1", 255}, {"0.5", 128}, {"0", 0}} {
		var value probabilities.ProbabilityMessage
		if err := value.UnmarshalJSON([]byte(`{"one":` + c.json + `}`)); err != nil || uint8(value.One.Value) != c.bits {
			t.Errorf("%s: %d %v", c.json, value.One.Value, err)
		}
	}
	for _, bad := range []string{"-0.1", "1.01", "2", "-1", `"0.5"`, `"NaN"`} {
		var value probabilities.ProbabilityMessage
		if err := value.UnmarshalJSON([]byte(`{"one":` + bad + `}`)); err == nil {
			t.Errorf("read %s", bad)
		}
	}
}
