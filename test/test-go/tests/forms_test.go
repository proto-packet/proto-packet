package tests

import (
	"bytes"
	"fmt"
	"math"
	"reflect"
	"slices"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
)

// The forms of the types of the vectors are checked by reflection, so every vector runs.
// - A form is a ref, a buf, a mut or a builder.
// - A getter of a ref is named like the field of the native value, or like its case.

// runtime is the import path of the runtime, whose generic types the views are.
const runtime = "github.com/proto-packet/proto-packet/dep/dep-go"

// The methods of the refs, which a getter of a field or a case named like one has a `_` after.
var (
	structRefMethods  = []string{"AppendBinary", "Buf", "Decode", "MarshalBinary", "Validate", "View"}
	messageRefMethods = []string{"AppendBinary", "Buf", "Decode", "MarshalBinary", "UnknownFields", "Validate", "View"}
	variantRefMethods = []string{"AppendBinary", "Buf", "Decode", "MarshalBinary", "Tag", "Validate", "Value", "View"}
)

// errorType is the type of an error.
var errorType = reflect.TypeFor[error]()

// unknownFieldsType is the type of the unknown fields of a message.
var unknownFieldsType = reflect.TypeFor[protopacket.UnknownFields]()

// call calls the fn by reflection, with the args.
func call(fn any, args ...reflect.Value) []reflect.Value {
	return reflect.ValueOf(fn).Call(args)
}

// errorOf gets the error of a result, which is nil when there is none.
func errorOf(result reflect.Value) error {
	if result.IsNil() {
		return nil
	}
	return result.Interface().(error)
}

// made gets the value a fn made, and fails the test with its error.
func made(t *testing.T, what string, results []reflect.Value) (reflect.Value, bool) {
	t.Helper()
	if err := errorOf(results[1]); err != nil {
		t.Errorf("%s: %v", what, err)
		return reflect.Value{}, false
	}
	return results[0], true
}

// methods gets a value with the methods of the form, which are on a pointer for most of them.
func methods(form reflect.Value) reflect.Value {
	switch form.Kind() {
	case reflect.Interface:
		return methods(form.Elem())
	case reflect.Pointer, reflect.Slice:
		return form
	default:
		p := reflect.New(form.Type())
		p.Elem().Set(form)
		return p
	}
}

// method calls the method with the name of the form.
func method(form reflect.Value, name string, args ...reflect.Value) []reflect.Value {
	m := methods(form).MethodByName(name)
	if !m.IsValid() {
		panic(fmt.Sprintf("%s has no method %s", form.Type(), name))
	}
	return m.Call(args)
}

// checkEncodes checks that the form encodes to the bytes, and appends them after a prefix.
//
// The bytes after the prefix have a fill first, so a byte the form doesn't write is seen.
func checkEncodes(t *testing.T, what string, form reflect.Value, want []byte) {
	t.Helper()
	results := method(form, "MarshalBinary")
	if err := errorOf(results[1]); err != nil {
		t.Errorf("%s: encode: %v", what, err)
		return
	}
	if got := results[0].Bytes(); !bytes.Equal(got, want) {
		t.Errorf("%s: encode\n got: %x\nwant: %x", what, got, want)
	}
	for _, fill := range []byte{0x00, 0xFF, 0xAA} {
		buffer := bytes.Repeat([]byte{fill}, 3+len(want)+3)
		prefix := buffer[:3]
		results := method(form, "AppendBinary", reflect.ValueOf(prefix))
		got := results[0].Bytes()
		if err := errorOf(results[1]); err != nil {
			t.Errorf("%s: append: %v", what, err)
		} else if !bytes.Equal(got[:3], []byte{fill, fill, fill}) || !bytes.Equal(got[3:], want) {
			t.Errorf("%s: append on %#02x\n got: %x\nwant: %x", what, fill, got[3:], want)
		}
	}
}

// checkDecodes checks that the form decodes to the native value.
func checkDecodes(t *testing.T, what string, form reflect.Value, native any) {
	t.Helper()
	decoded := method(form, "Decode")[0]
	if !same(decoded, reflect.ValueOf(native)) {
		t.Errorf("%s: decode\n got: %#v\nwant: %#v", what, decoded, native)
	}
}

// same checks if two values are equal, through pointers and interfaces.
//
// A float is compared by its bits, so a NaN equals itself.
// A nil slice equals an empty one.
func same(a, b reflect.Value) bool {
	for a.Kind() == reflect.Interface || a.Kind() == reflect.Pointer {
		if a.IsNil() {
			break
		}
		a = a.Elem()
	}
	for b.Kind() == reflect.Interface || b.Kind() == reflect.Pointer {
		if b.IsNil() {
			break
		}
		b = b.Elem()
	}
	if a.Type() != b.Type() {
		return false
	}
	switch a.Kind() {
	case reflect.Interface, reflect.Pointer:
		return a.IsNil() == b.IsNil()
	case reflect.Bool:
		return a.Bool() == b.Bool()
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		return a.Int() == b.Int()
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return a.Uint() == b.Uint()
	case reflect.Float32, reflect.Float64:
		return math.Float64bits(a.Float()) == math.Float64bits(b.Float())
	case reflect.String:
		return a.String() == b.String()
	case reflect.Struct:
		for i := range a.NumField() {
			if !same(a.Field(i), b.Field(i)) {
				return false
			}
		}
		return true
	case reflect.Slice, reflect.Array:
		if a.Len() != b.Len() {
			return false
		}
		for i := range a.Len() {
			if !same(a.Index(i), b.Index(i)) {
				return false
			}
		}
		return true
	case reflect.Map:
		if a.Len() != b.Len() {
			return false
		}
		for entry := a.MapRange(); entry.Next(); {
			if value, ok := mapValue(b, entry.Key()); !ok || !same(entry.Value(), value) {
				return false
			}
		}
		return true
	default:
		panic(fmt.Sprintf("can't compare %s", a.Type()))
	}
}

// mapValue gets the value of the key of the map, which is found by `same` when it is a NaN.
func mapValue(m, key reflect.Value) (reflect.Value, bool) {
	if value := m.MapIndex(key); value.IsValid() {
		return value, true
	}
	for entry := m.MapRange(); entry.Next(); {
		if same(entry.Key(), key) {
			return entry.Value(), true
		}
	}
	return reflect.Value{}, false
}

// isGeneric checks if the type is a generic type of the runtime with the name. (ex: `Option`)
func isGeneric(t reflect.Type, name string) bool {
	return t.PkgPath() == runtime && strings.HasPrefix(t.Name(), name+"[")
}

// isRef checks if the type is the ref of a struct, a message or a variant.
func isRef(t reflect.Type) bool {
	_, ok := t.MethodByName("Validate")
	return t.Kind() == reflect.Slice && t.Elem().Kind() == reflect.Uint8 && ok
}

// presence gets if the native optional value is present, and its value when it is.
//
// It is an option, or a pointer that is nil when it is absent.
func presence(native reflect.Value) (bool, reflect.Value) {
	if native.Kind() == reflect.Pointer {
		if native.IsNil() {
			return false, reflect.Value{}
		}
		return true, native.Elem()
	}
	return native.FieldByName("Valid").Bool(), native.FieldByName("Value")
}

// deref gets the value of a pointer, or the zero value for a nil one, and the value of an
// interface.
func deref(native reflect.Value) reflect.Value {
	for {
		switch native.Kind() {
		case reflect.Pointer:
			if native.IsNil() {
				return reflect.Zero(native.Type().Elem())
			}
			native = native.Elem()
		case reflect.Interface:
			native = native.Elem()
		default:
			return native
		}
	}
}

// bytesOf gets the bytes of a slice or an array of bytes.
func bytesOf(v reflect.Value) []byte {
	b := make([]byte, v.Len())
	for i := range b {
		b[i] = byte(v.Index(i).Uint())
	}
	return b
}

// checkView checks that the view got from a ref is the native value, deeply.
func checkView(t *testing.T, path string, view, native reflect.Value) {
	t.Helper()
	vt := view.Type()
	if isGeneric(vt, "Option") {
		present, value := presence(native)
		if view.FieldByName("Valid").Bool() != present {
			t.Errorf("%s: present: %v, want %v", path, !present, present)
		} else if present {
			checkView(t, path, view.FieldByName("Value"), value)
		}
		return
	}
	native = deref(native)
	switch {
	case isRef(vt):
		checkRef(t, path, view, native)
	case vt == reflect.TypeFor[[]byte]():
		if got, want := view.Bytes(), bytesOf(native); !bytes.Equal(got, want) {
			t.Errorf("%s: %x, want %x", path, got, want)
		}
	case isGeneric(vt, "ListRef"):
		n := int(method(view, "Len")[0].Int())
		if n != native.Len() {
			t.Errorf("%s: len %d, want %d", path, n, native.Len())
			return
		}
		if count := countAll(view); count != n {
			t.Errorf("%s: all gets %d, want %d", path, count, n)
		}
		for i := range n {
			element := method(view, "At", reflect.ValueOf(i))[0]
			checkView(t, fmt.Sprintf("%s[%d]", path, i), element, native.Index(i))
		}
	case isGeneric(vt, "SetRef"):
		n := int(method(view, "Len")[0].Int())
		if n != native.Len() {
			t.Errorf("%s: len %d, want %d", path, n, native.Len())
			return
		}
		for i := range n {
			element := method(view, "At", reflect.ValueOf(i))[0]
			if !same(element, native.Index(i)) {
				t.Errorf("%s[%d]: %#v, want %#v", path, i, element, native.Index(i))
			}
			if !method(view, "Contains", native.Index(i))[0].Bool() {
				t.Errorf("%s: doesn't contain %#v", path, native.Index(i))
			}
		}
	case isGeneric(vt, "MapRef"):
		checkMapView(t, path, view, native)
	default:
		if !same(view, native) {
			t.Errorf("%s: %#v, want %#v", path, view, native)
		}
	}
}

// countAll counts the elements or the entries that the `All` method of the view yields.
func countAll(view reflect.Value) int {
	count := 0
	seq := method(view, "All")[0]
	yield := reflect.MakeFunc(seq.Type().In(0), func([]reflect.Value) []reflect.Value {
		count++
		return []reflect.Value{reflect.ValueOf(true)}
	})
	seq.Call([]reflect.Value{yield})
	return count
}

// checkMapView checks that the view of a map is the native map, or its entries.
func checkMapView(t *testing.T, path string, view, native reflect.Value) {
	t.Helper()
	n := int(method(view, "Len")[0].Int())
	if n != native.Len() {
		t.Errorf("%s: len %d, want %d", path, n, native.Len())
		return
	}
	if count := countAll(view); count != n {
		t.Errorf("%s: all gets %d, want %d", path, count, n)
	}
	for i := range n {
		key := method(view, "Key", reflect.ValueOf(i))[0]
		var value reflect.Value
		if native.Kind() == reflect.Map {
			var ok bool
			if value, ok = mapValue(native, key); !ok {
				t.Errorf("%s: no key %#v", path, key)
				continue
			}
		} else {
			entry := native.Index(i)
			if !same(key, entry.FieldByName("Key")) {
				t.Errorf("%s: key %d: %#v, want %#v", path, i, key, entry.FieldByName("Key"))
			}
			value = entry.FieldByName("Value")
		}
		where := fmt.Sprintf("%s[%v]", path, key)
		checkView(t, where, method(view, "Value", reflect.ValueOf(i))[0], value)
		got := method(view, "Get", key)
		if !got[1].Bool() {
			t.Errorf("%s: no value got", where)
		} else {
			checkView(t, where, got[0], value)
		}
	}
}

// checkRef checks that each getter of the ref gets the field or the case of the native value.
func checkRef(t *testing.T, path string, ref, native reflect.Value) {
	t.Helper()
	native = deref(native)
	if decode, _ := ref.Type().MethodByName("Decode"); decode.Type.Out(0).Kind() == reflect.Interface {
		checkVariantRef(t, path, ref, native)
		return
	}
	fixed := structRefMethods
	fields := native.NumField()
	if f, ok := native.Type().FieldByName("UnknownFields"); ok && f.Type == unknownFieldsType {
		fixed = messageRefMethods
		fields--
		got := method(ref, "UnknownFields")[0]
		if !same(got, native.FieldByName("UnknownFields")) {
			t.Errorf("%s: unknown fields %#v, want %#v", path, got, native.FieldByName("UnknownFields"))
		}
	}
	if getters := ref.NumMethod() - len(fixed); getters != fields {
		t.Errorf("%s: %d getters, want %d", path, getters, fields)
	}
	for i := range native.NumField() {
		field := native.Type().Field(i)
		if field.Type == unknownFieldsType {
			continue
		}
		getter := field.Name
		if slices.Contains(fixed, getter) {
			getter += "_"
		}
		m := ref.MethodByName(getter)
		if !m.IsValid() {
			t.Errorf("%s: no getter %s", path, getter)
			continue
		}
		checkView(t, path+"."+field.Name, m.Call(nil)[0], native.Field(i))
	}
}

// checkVariantRef checks that the getter of the native value's case gets its value, and no other.
func checkVariantRef(t *testing.T, path string, ref, native reflect.Value) {
	t.Helper()
	variant := strings.TrimSuffix(ref.Type().Name(), "Ref")
	suffix := strings.TrimPrefix(native.Type().Name(), variant)
	tag := method(ref, "Tag")[0].Uint()
	getter := suffix
	if suffix == "Unrecognized" {
		getter = ""
		if want := native.FieldByName("Tag").Uint(); tag != want {
			t.Errorf("%s: tag %d, want %d", path, tag, want)
		}
		if got, want := method(ref, "Value")[0].Bytes(), native.FieldByName("Value").Bytes(); !bytes.Equal(got, want) {
			t.Errorf("%s: value %x, want %x", path, got, want)
		}
	} else if slices.Contains(variantRefMethods, getter) {
		getter += "_"
	}
	found := getter == ""
	for i := range ref.NumMethod() {
		name := ref.Type().Method(i).Name
		if slices.Contains(variantRefMethods, name) {
			continue
		}
		results := ref.Method(i).Call(nil)
		is := results[len(results)-1].Bool()
		if is != (name == getter) {
			t.Errorf("%s: %s is %v", path, name, is)
		}
		if name == getter {
			found = true
			if len(results) == 2 {
				checkView(t, path+"."+suffix, results[0], native.FieldByName("Value"))
			}
		}
	}
	if !found {
		t.Errorf("%s: no getter %s", path, getter)
	}
}

// fieldsOf gets the native struct of a struct or a message.
func fieldsOf(native any) reflect.Value {
	return reflect.ValueOf(native).Elem()
}

// TestForms checks the forms of each vector of the types.
//   - The ref of its bytes gets each field like the native value has it, and encodes to the bytes.
//   - The bufs of its bytes, its native value and its ref encode to the bytes, and decode to the
//     value.
//   - The builder of its native value encodes to the bytes.
func TestForms(t *testing.T) {
	vectors := readVectors(t)
	for i, v := range vectors {
		c, f := codecs[v.Type], formsOf[v.Type]
		if f.newRef == nil {
			t.Errorf("line %d: no forms of %s", i+1, v.Type)
			continue
		}
		b := unhex(t, v.Hex)
		native, err := c.unmarshal(b)
		if err != nil {
			t.Errorf("line %d: decode %s: %v", i+1, v.Type, err)
			continue
		}
		name := fmt.Sprintf("line %d: %s", i+1, v.Type)
		checkEncodes(t, name+": native", reflect.ValueOf(native), b)
		ref, ok := made(t, name+": ref", call(f.newRef, reflect.ValueOf(b)))
		if !ok {
			continue
		}
		checkEncodes(t, name+": ref", ref, b)
		checkDecodes(t, name+": ref", ref, native)
		checkRef(t, name+": ref", ref, reflect.ValueOf(native))
		bufs := map[string][]reflect.Value{
			"buf of bytes": call(f.newBuf, reflect.ValueOf(bytes.Clone(b))),
			"buf of value": call(f.bufOf, reflect.ValueOf(native)),
			"buf of ref":   {method(ref, "Buf")[0], reflect.Zero(errorType)},
		}
		for what, results := range bufs {
			if buf, ok := made(t, name+": "+what, results); ok {
				checkEncodes(t, name+": "+what, buf, b)
				checkDecodes(t, name+": "+what, buf, native)
				checkRef(t, name+": "+what, method(buf, "Ref")[0], reflect.ValueOf(native))
			}
		}
		if f.newMut != nil {
			if mut, ok := made(t, name+": mut", call(f.newMut, reflect.ValueOf(bytes.Clone(b)))); ok {
				checkRef(t, name+": mut", method(mut, "Ref")[0], reflect.ValueOf(native))
			}
		}
		if f.builderOf != nil {
			checkEncodes(t, name+": builder", call(f.builderOf, reflect.ValueOf(native))[0], b)
		}
	}
}

// TestFormsOneEncoding checks that the forms accept a change to the bytes iff the decoding does.
//   - The ref of a change that is accepted gets the value it decodes to.
func TestFormsOneEncoding(t *testing.T) {
	changes := 0
	for i, v := range readVectors(t) {
		c, f := codecs[v.Type], formsOf[v.Type]
		if f.newRef == nil {
			t.Errorf("line %d: no forms of %s", i+1, v.Type)
			continue
		}
		b := unhex(t, v.Hex)
		changed := make([][]byte, 0, 9*len(b)+1)
		for offset := range b {
			for bit := range 8 {
				flipped := bytes.Clone(b)
				flipped[offset] ^= 1 << bit
				changed = append(changed, flipped)
			}
			changed = append(changed, bytes.Clone(b[:offset]))
		}
		changed = append(changed, append(bytes.Clone(b), 0))
		for _, change := range changed {
			changes++
			name := fmt.Sprintf("line %d: %s: %x", i+1, v.Type, change)
			native, err := c.unmarshal(change)
			results := call(f.newRef, reflect.ValueOf(change))
			if got := errorOf(results[1]); (got == nil) != (err == nil) {
				t.Errorf("%s: ref: %v, decode: %v", name, got, err)
			} else if err == nil {
				checkRef(t, name, results[0], reflect.ValueOf(native))
			}
			if got := errorOf(call(f.newBuf, reflect.ValueOf(change))[1]); (got == nil) != (err == nil) {
				t.Errorf("%s: buf: %v, decode: %v", name, got, err)
			}
			if f.newMut != nil {
				if got := errorOf(call(f.newMut, reflect.ValueOf(change))[1]); (got == nil) != (err == nil) {
					t.Errorf("%s: mut: %v, decode: %v", name, got, err)
				}
			}
		}
	}
	t.Logf("%d changes", changes)
}

// byType gets the bytes of the vectors of each type.
func byType(t *testing.T) map[string][][]byte {
	t.Helper()
	types := map[string][][]byte{}
	for _, v := range readVectors(t) {
		types[v.Type] = append(types[v.Type], unhex(t, v.Hex))
	}
	return types
}

// with gets a copy of the native struct or message with the field set to the value.
func with(native any, field int, value reflect.Value) any {
	p := reflect.New(reflect.TypeOf(native).Elem())
	p.Elem().Set(reflect.ValueOf(native).Elem())
	p.Elem().Field(field).Set(value)
	return p.Interface()
}

// checkSet checks that a setter makes the bytes of the expected value, or keeps them on an error.
//
// It gets the kind of the set: in place, resized or failed.
func checkSet(t *testing.T, what string, setter reflect.Value, value reflect.Value, bytesOf func() []byte, expected any) string {
	t.Helper()
	before := bytes.Clone(bytesOf())
	want, wantErr := protopacket.Marshal(expected.(protopacket.Encodable))
	err := errorOf(setter.Call([]reflect.Value{value})[0])
	switch {
	case wantErr != nil && err == nil:
		t.Errorf("%s: no error, want %v", what, wantErr)
	case wantErr != nil && !bytes.Equal(bytesOf(), before):
		t.Errorf("%s: changed on an error", what)
	case wantErr == nil && err != nil:
		t.Errorf("%s: %v", what, err)
	case wantErr == nil && !bytes.Equal(bytesOf(), want):
		t.Errorf("%s\n got: %x\nwant: %x", what, bytesOf(), want)
	}
	switch {
	case wantErr != nil:
		return "failed"
	case len(want) == len(before):
		return "in place"
	default:
		return "resized"
	}
}

// TestSetters checks the setters of the bufs and the muts, for each pair of vectors of a type.
//   - A field of a buf of the first is set to the second's field, and to its zero value.
//   - So is a fixed-size field of a mut of a struct.
//   - A buf of a variant is set to the case of the second.
func TestSetters(t *testing.T) {
	sets := map[string]int{}
	for typeName, vectors := range byType(t) {
		c, f := codecs[typeName], formsOf[typeName]
		for i, first := range vectors {
			for j, second := range vectors {
				name := fmt.Sprintf("%s: %d to %d", typeName, i, j)
				a, errA := c.unmarshal(first)
				b, errB := c.unmarshal(second)
				if errA != nil || errB != nil {
					t.Fatalf("%s: decode: %v, %v", name, errA, errB)
				}
				newBuf := func() (reflect.Value, func() []byte) {
					buf, _ := made(t, name, call(f.newBuf, reflect.ValueOf(bytes.Clone(first))))
					p := methods(buf)
					return p, func() []byte { return method(p, "MarshalBinary")[0].Bytes() }
				}
				if !isPacket(a) {
					sets["variant buf"] += setCase(t, name, newBuf, b)
					continue
				}
				fields := fieldsOf(b)
				for k := range fields.NumField() {
					field := fields.Type().Field(k)
					if field.Type == unknownFieldsType {
						continue
					}
					for _, value := range []reflect.Value{fields.Field(k), reflect.Zero(field.Type)} {
						expected := with(a, k, value)
						buf, bytesOfBuf := newBuf()
						what := fmt.Sprintf("%s: buf: %s = %#v", name, field.Name, value)
						setter := buf.MethodByName("Set" + field.Name)
						sets["buf "+checkSet(t, what, setter, value, bytesOfBuf, expected)]++
						if f.newMut == nil {
							continue
						}
						mut, _ := made(t, name, call(f.newMut, reflect.ValueOf(bytes.Clone(first))))
						if setter := mut.MethodByName("Set" + field.Name); setter.IsValid() {
							what := fmt.Sprintf("%s: mut: %s = %#v", name, field.Name, value)
							sets["mut "+checkSet(t, what, setter, value, mut.Bytes, expected)]++
						}
					}
				}
			}
		}
	}
	t.Logf("sets: %v", sets)
}

// isPacket checks if the native value is a struct or a message.
func isPacket(native any) bool {
	_, ok := native.(protopacket.Packet)
	return ok
}

// setCase sets a buf of a variant to the case of the native value, and gets the number of sets.
//
// A case of a tag the schema doesn't have has no setter.
func setCase(t *testing.T, name string, newBuf func() (reflect.Value, func() []byte), native any) int {
	t.Helper()
	buf, bytesOfBuf := newBuf()
	variant := strings.TrimSuffix(buf.Elem().Type().Name(), "Buf")
	value := reflect.ValueOf(native).Elem()
	suffix := strings.TrimPrefix(value.Type().Name(), variant)
	if suffix == "Unrecognized" {
		return 0
	}
	setter := buf.MethodByName("Set" + suffix)
	if !setter.IsValid() {
		t.Errorf("%s: no setter of %s", name, suffix)
		return 0
	}
	var args []reflect.Value
	if value.NumField() > 0 {
		args = append(args, value.Field(0))
	}
	want, _ := protopacket.MarshalVariant(native.(protopacket.Encodable))
	if err := errorOf(setter.Call(args)[0]); err != nil {
		t.Errorf("%s: set %s: %v", name, suffix, err)
	} else if got := bytesOfBuf(); !bytes.Equal(got, want) {
		t.Errorf("%s: set %s\n got: %x\nwant: %x", name, suffix, got, want)
	}
	return 1
}
