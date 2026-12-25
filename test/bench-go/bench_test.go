// Package bench measures the speed and the size of the generated ProtoPacket Go code.
//
// See the README.md.
package bench

import (
	"runtime"
	"testing"

	"github.com/proto-packet/proto-packet/test/bench-go/cases"
)

// TestCases checks every case, and logs its size.
func TestCases(t *testing.T) {
	for _, entry := range cases.All {
		t.Run(entry.Name, func(t *testing.T) {
			t.Parallel()
			c := entry.Create()
			if c.Name() != entry.Name {
				t.Errorf("name: %s", c.Name())
			}
			if err := c.Check(); err != nil {
				t.Error(err)
			}
			t.Logf("%d bytes, %d bytes of JSON", c.Size(), c.JSONSize())
		})
	}
}

// run times the function on every case.
//
//   - Each time is for one whole value of the dataset. (ex: the whole log)
//   - A case is checked before it is timed, so a broken one can't post a fast number.
func run(b *testing.B, timed func(c cases.Case)) {
	for _, entry := range cases.All {
		b.Run(entry.Name, func(b *testing.B) {
			c := entry.Create()
			if err := c.Check(); err != nil {
				b.Fatal(err)
			}
			b.ReportAllocs()
			runtime.GC()
			for b.Loop() {
				timed(c)
			}
		})
	}
}

// BenchmarkEncode times the native value to new bytes.
func BenchmarkEncode(b *testing.B) {
	run(b, func(c cases.Case) { c.Encode() })
}

// BenchmarkEncodeTo times the native value to bytes that are reused.
func BenchmarkEncodeTo(b *testing.B) {
	run(b, func(c cases.Case) { c.EncodeTo() })
}

// BenchmarkDecode times bytes that aren't trusted to a native value.
func BenchmarkDecode(b *testing.B) {
	run(b, func(c cases.Case) { c.Decode() })
}

// BenchmarkValidate times the check of bytes that aren't trusted, without reading the values.
func BenchmarkValidate(b *testing.B) {
	run(b, func(c cases.Case) { c.Validate() })
}

// BenchmarkReadAll times the check of the bytes, and then reading every field of a ref.
func BenchmarkReadAll(b *testing.B) {
	run(b, func(c cases.Case) { c.ReadAll() })
}

// BenchmarkReadAllTrusted times reading every field of a ref, with no validation.
func BenchmarkReadAllTrusted(b *testing.B) {
	run(b, func(c cases.Case) { c.ReadAllTrusted() })
}

// BenchmarkReadOne times reading one field of a late element of a ref, with no validation.
func BenchmarkReadOne(b *testing.B) {
	run(b, func(c cases.Case) { c.ReadOne() })
}

// BenchmarkBuildNative times the data of the program to a native value, and then to bytes.
func BenchmarkBuildNative(b *testing.B) {
	run(b, func(c cases.Case) { c.BuildNative() })
}

// BenchmarkBuild times the data of the program to bytes, with the generated builder.
func BenchmarkBuild(b *testing.B) {
	run(b, func(c cases.Case) { c.Build() })
}

// BenchmarkToJSON times the native value to JSON.
func BenchmarkToJSON(b *testing.B) {
	run(b, func(c cases.Case) { c.ToJSON() })
}

// BenchmarkFromJSON times JSON to a native value.
func BenchmarkFromJSON(b *testing.B) {
	run(b, func(c cases.Case) { c.FromJSON() })
}
