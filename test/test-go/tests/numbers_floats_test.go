package tests

import (
	"errors"
	"math"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	floats "github.com/proto-packet/proto-packet/test/test-go/schema/numbers/floats"
)

// half creates the f16 of the bits.
func half(t *testing.T, bits uint16) protopacket.Float16 {
	t.Helper()
	v, ok := protopacket.Float16FromBits(bits)
	if !ok {
		t.Fatalf("bits %#06x", bits)
	}
	return v
}

// quad creates the f128 of the bits.
func quad(t *testing.T, hi, lo uint64) protopacket.Float128 {
	t.Helper()
	v, ok := protopacket.Float128FromBits(protopacket.Uint128{Hi: hi, Lo: lo})
	if !ok {
		t.Fatalf("bits %#016x %016x", hi, lo)
	}
	return v
}

// quadText creates the f128 of the text.
func quadText(t *testing.T, text string) protopacket.Float128 {
	t.Helper()
	v, ok := protopacket.ParseFloat128(text)
	if !ok {
		t.Fatalf("text %q", text)
	}
	return v
}

// The high bits of f128 values. (ex: quadOne is 1.0)
const (
	quadOne  uint64 = 0x3FFF_0000_0000_0000
	quadMax  uint64 = 0x7FFE_FFFF_FFFF_FFFF
	quadInf  uint64 = 0x7FFF_0000_0000_0000
	quadNaN  uint64 = 0x7FFF_8000_0000_0000
	quadSign uint64 = 0x8000_0000_0000_0000
)

// TestFloat16 checks the conversions, the text, the bits and the order of an f16.
func TestFloat16(t *testing.T) {
	// the nearest f16, with ties to even
	for _, c := range []struct {
		value float64
		bits  uint16
	}{
		{1.0, 0x3C00},
		{-2.0, 0xC000},
		{0.1, 0x2E66},
		{65504.0, 0x7BFF},
		{65519.99, 0x7BFF},
		{65520.0, 0x7C00},
		{1e10, 0x7C00},
		{-1e10, 0xFC00},
		{math.Ldexp(1, -24), 0x0001},
		{math.Ldexp(1, -25), 0x0000},
		{math.Ldexp(1, -25) * 1.000001, 0x0001},
		{3 * math.Ldexp(1, -25), 0x0002},
		{math.Ldexp(1, -14), 0x0400},
		{math.Ldexp(1, -14) - math.Ldexp(1, -24), 0x03FF},
		{1 + math.Ldexp(1, -11), 0x3C00},
		{1 + 3*math.Ldexp(1, -11), 0x3C02},
		{math.Copysign(0, -1), 0x0000},
		{math.NaN(), 0x7E00},
		{math.Inf(1), 0x7C00},
		{math.Inf(-1), 0xFC00},
		{1e-300, 0x0000},
	} {
		if bits := protopacket.Float16From(c.value).Bits(); bits != c.bits {
			t.Errorf("%v: got %#06x, want %#06x", c.value, bits, c.bits)
		}
	}

	// an f16 is exact as an f32 and an f64, and its text is read back as it
	for bits := range 1 << 16 {
		value, ok := protopacket.Float16FromBits(uint16(bits))
		if !ok {
			continue
		}
		if protopacket.Float16From(value.Float64()) != value || protopacket.Float16From(float64(value.Float32())) != value {
			t.Errorf("%#06x: %v", bits, value.Float64())
		}
		if value.IsNaN() || !value.IsFinite() {
			continue
		}
		if read := readHalf(t, value.String()); read != value {
			t.Errorf("%#06x: %s is %#06x", bits, value, read.Bits())
		}
	}

	// the text of an f16 is its shortest decimal, like its JSON
	for _, c := range []struct {
		bits uint16
		text string
	}{
		{0x2E66, "0.1"},
		{0x7BFF, "65500.0"},
		{0x3C01, "1.001"},
		{0x0001, "6e-8"},
		{0x7E00, "NaN"},
		{0xFC00, "-Infinity"},
	} {
		if text := half(t, c.bits).String(); text != c.text {
			t.Errorf("%#06x: got %s, want %s", c.bits, text, c.text)
		}
	}

	// -0.0 and any NaN but the one NaN aren't values
	for _, c := range []struct {
		bits    uint16
		isValid bool
	}{
		{0x0000, true}, {0x8000, false}, {0x7C00, true}, {0x7E00, true},
		{0x7E01, false}, {0x7C01, false}, {0xFE00, false}, {0x8001, true},
	} {
		if _, ok := protopacket.Float16FromBits(c.bits); ok != c.isValid {
			t.Errorf("%#06x: valid %v", c.bits, ok)
		}
	}

	// an f16 is ordered by number, with the NaN last
	ordered := []uint16{0xFC00, 0xBC00, 0x8001, 0x0000, 0x0001, 0x7C00, 0x7E00}
	for i := 1; i < len(ordered); i++ {
		a, b := half(t, ordered[i-1]), half(t, ordered[i])
		if a.Compare(b) >= 0 || b.Compare(a) <= 0 || a.Compare(a) != 0 {
			t.Errorf("%#06x isn't less than %#06x", ordered[i-1], ordered[i])
		}
	}
}

// writeJSON gets the JSON the fn writes.
func writeJSON(t *testing.T, write func(w *protopacket.JSONWriter)) string {
	t.Helper()
	w := protopacket.NewJSONWriter(nil)
	write(&w)
	b, err := w.Finish(nil)
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// readHalf reads the f16 of the JSON number.
func readHalf(t *testing.T, text string) protopacket.Float16 {
	t.Helper()
	r := protopacket.NewJSONReader([]byte(text))
	v := r.Float16()
	if err := r.Finish(); err != nil {
		t.Fatalf("read %s: %v", text, err)
	}
	return v
}

// TestFloat128 checks the conversions, the bits and the order of an f128.
func TestFloat128(t *testing.T) {
	// an f64 is exact as an f128
	for _, c := range []struct {
		value  float64
		hi, lo uint64
	}{
		{1.0, quadOne, 0},
		{-1.0, quadOne | quadSign, 0},
		{0.5, 0x3FFE << 48, 0},
		{math.Copysign(0, -1), 0, 0},
		{math.NaN(), quadNaN, 0},
		{math.Inf(1), quadInf, 0},
		{math.Float64frombits(1), (16383 - 1074) << 48, 0},
		{math.MaxFloat64, 0x43FE<<48 | 1<<48 - 1, 0xF000_0000_0000_0000},
	} {
		float := protopacket.Float128From(c.value)
		if float.Bits() != (protopacket.Uint128{Hi: c.hi, Lo: c.lo}) {
			t.Errorf("%v: got %v", c.value, float.Bits())
		}
		if back := float.Float64(); back != c.value && !(back != back && c.value != c.value) {
			t.Errorf("%v: back %v", c.value, back)
		}
	}

	// the nearest f64 to an f128, with ties to even
	const tie = 1 << 59
	for _, c := range []struct {
		hi, lo uint64
		value  float64
	}{
		{quadOne, tie, 1.0},
		{quadOne, tie | 1, 1 + math.Ldexp(1, -52)},
		{quadOne, tie | 1<<60, 1 + math.Ldexp(1, -51)},
		{quadMax, math.MaxUint64, math.Inf(1)},
		{0, 1, 0},
		{(16383 - 1075) << 48, 0, 0},
		{(16383 - 1075) << 48, 1, math.Float64frombits(1)},
		{0x43FE<<48 | 1<<48 - 1, 0xF800_0000_0000_0000, math.Inf(1)},
	} {
		if v := quad(t, c.hi, c.lo).Float64(); v != c.value {
			t.Errorf("%#016x %016x: got %v, want %v", c.hi, c.lo, v, c.value)
		}
	}

	// -0.0 and any NaN but the one NaN aren't values
	for _, c := range []struct {
		hi, lo  uint64
		isValid bool
	}{
		{0, 0, true},
		{quadSign, 0, false},
		{quadNaN, 0, true},
		{quadNaN, 1, false},
		{quadNaN | quadSign, 0, false},
		{quadInf, 1, false},
	} {
		if _, ok := protopacket.Float128FromBits(protopacket.Uint128{Hi: c.hi, Lo: c.lo}); ok != c.isValid {
			t.Errorf("%#016x %016x: valid %v", c.hi, c.lo, ok)
		}
	}

	// an f128 is ordered by number, with the NaN last
	ordered := [][2]uint64{{quadInf | quadSign, 0}, {quadOne | quadSign, 0}, {0, 0}, {0, 1}, {quadInf, 0}, {quadNaN, 0}}
	for i := 1; i < len(ordered); i++ {
		a, b := quad(t, ordered[i-1][0], ordered[i-1][1]), quad(t, ordered[i][0], ordered[i][1])
		if a.Compare(b) >= 0 || b.Compare(a) <= 0 || a.Compare(a) != 0 {
			t.Errorf("%v isn't less than %v", a, b)
		}
	}
}

// TestFloat128Text checks that the text of an f128 is its shortest decimal, and is read back as it.
func TestFloat128Text(t *testing.T) {
	for _, c := range []struct {
		hi, lo uint64
		text   string
	}{
		{0, 0, "0.0"},
		{quadOne, 0, "1.0"},
		{quadOne | quadSign, 0, "-1.0"},
		{0x3FFB_9999_9999_9999, 0x9999_9999_9999_999A, "0.1"},
		{0x3FFE << 48, 0, "0.5"},
		{quadNaN, 0, "NaN"},
		{quadInf, 0, "Infinity"},
		{quadInf | quadSign, 0, "-Infinity"},
	} {
		value := quad(t, c.hi, c.lo)
		if text := value.String(); text != c.text {
			t.Errorf("%v: got %s, want %s", value.Bits(), text, c.text)
		}
		if read := quadText(t, c.text); read != value {
			t.Errorf("%s: got %v", c.text, read.Bits())
		}
	}
	for _, c := range [][2]string{
		{"1e15", "1000000000000000.0"},
		{"1e16", "1e+16"},
		{"12345.678", "12345.678"},
		{"0.00001", "0.00001"},
		{"0.000001", "1e-6"},
		{"-1.5e-300", "-1.5e-300"},
		{"1.189731495357231765085759326628007e4932", "1.189731495357231765085759326628007e+4932"},
		{"6.475175119438025110924438958227647e-4966", "6e-4966"},
		{"1e5000", "Infinity"},
		{"-1e5000", "-Infinity"},
		{"1e-5000", "0.0"},
		{"-0", "0.0"},
		{"0012.50", "12.5"},
		{"3.3e-4966", "6e-4966"},
		{"3.2e-4966", "0.0"},
	} {
		if text := quadText(t, c[0]).String(); text != c[1] {
			t.Errorf("%s: got %s, want %s", c[0], text, c[1])
		}
	}
	if bits := quadText(t, "1.189731495357231765085759326628007e4932").Bits(); bits != (protopacket.Uint128{Hi: quadMax, Lo: math.MaxUint64}) {
		t.Errorf("the largest is %v", bits)
	}
	if bits := quadText(t, "6e-4966").Bits(); bits != (protopacket.Uint128{Lo: 1}) {
		t.Errorf("the smallest is %v", bits)
	}

	// the f128 of each f64 is read back from its text
	for _, value := range []float64{0.1, 1.0 / 3.0, 2.0 / 3.0, 1e-310, 123456789.0, math.MaxFloat64, 0x1p-1022} {
		float := protopacket.Float128From(value)
		if read := quadText(t, float.String()); read != float {
			t.Errorf("%v: %s is %v", value, float, read.Bits())
		}
	}

	// text that isn't a number is rejected
	for _, text := range []string{"", "-", "1.", ".5", "1e", "1e+", "+1", " 1", "1 ", "0x1", "inf", "nan", "1,5"} {
		if _, ok := protopacket.ParseFloat128(text); ok {
			t.Errorf("parsed %q", text)
		}
	}
}

// TestFloatFields checks that -0.0 and a NaN with the wrong bits are rejected wherever they are.
func TestFloatFields(t *testing.T) {
	value := floats.FloatFields{
		One:   half(t, 0x3C00),
		Two:   quad(t, quadOne, 0),
		Three: protopacket.Some(half(t, 0x3C00)),
		Six:   [2]protopacket.Float128{quad(t, quadOne, 0), quad(t, quadOne, 0)},
	}
	b := encode(t, &value)
	for _, field := range [][2]int{{0, 2}, {2, 16}, {18, 2}, {36, 16}} {
		invalid := append([]byte(nil), b...)
		offset, size := field[0], field[1]
		clear(invalid[offset : offset+size-1])
		invalid[offset+size-1] = 0x80
		if _, err := floats.NewFloatFieldsRef(invalid); !errors.Is(err, protopacket.ErrInvalidFloat) {
			t.Errorf("offset %d: %v", offset, err)
		}
	}
	message := floats.FloatMessage{Two: protopacket.Some(quad(t, quadOne, 0))}
	b = encode(t, &message)
	clear(b[len(b)-16:])
	b[len(b)-1] = 0x80
	if err := message.UnmarshalBinary(b); !errors.Is(err, protopacket.ErrInvalidFloat) {
		t.Errorf("decoded % x: %v", b, err)
	}
}

// TestFloatJSON checks that an f16 is the number of its shortest decimal, and an f128 is the text
// of it.
func TestFloatJSON(t *testing.T) {
	message := floats.FloatMessage{
		One:   protopacket.Some(half(t, 0x2E66)),
		Two:   protopacket.Some(quadText(t, "0.1")),
		Three: protopacket.Some([]protopacket.Float128{quad(t, quadNaN, 0), quad(t, quadInf|quadSign, 0), quad(t, quadMax, math.MaxUint64)}),
	}
	want := `{"one":0.1,"two":"0.1","three":["NaN","-Infinity","1.189731495357231765085759326628007e+4932"]}`
	if text := toJSON(t, &message); text != want {
		t.Errorf("got %s", text)
	}
	for _, c := range []struct {
		bits uint16
		json string
	}{{0x7BFF, "65500.0"}, {0x0001, "6e-8"}, {0x7E00, `"NaN"`}, {0xFC00, `"-Infinity"`}} {
		if text := writeJSON(t, func(w *protopacket.JSONWriter) { w.Float16(half(t, c.bits)) }); text != c.json {
			t.Errorf("%#06x: got %s, want %s", c.bits, text, c.json)
		}
	}

	// a number is read as the nearest f16, and one past the largest is rejected
	for _, c := range []struct {
		json string
		bits uint16
	}{{"0.1000001", 0x2E66}, {"65519", 0x7BFF}, {`"NaN"`, 0x7E00}, {`"-Infinity"`, 0xFC00}} {
		if v := readHalf(t, c.json); v.Bits() != c.bits {
			t.Errorf("%s: got %#06x", c.json, v.Bits())
		}
	}
	for _, bad := range []string{`{"one":65520}`, `{"one":1e300}`, `{"two":0.1}`, `{"two":"0.1x"}`} {
		var value floats.FloatMessage
		if err := value.UnmarshalJSON([]byte(bad)); err == nil {
			t.Errorf("read %s", bad)
		}
	}

	// a map of f128 keys is a list of entries, since a float isn't a text key
	value := floats.FloatFields{
		Seven: []protopacket.Float16{half(t, 0x3C00)},
		Eight: map[protopacket.Float128]protopacket.Float16{quad(t, quadOne, 0): half(t, 0x3C00)},
	}
	text := toJSON(t, &value)
	if want := `"eight":[["1.0",1.0]]`; !strings.Contains(text, want) {
		t.Errorf("got %s", text)
	}
}
