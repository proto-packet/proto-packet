package tests

import (
	"bytes"
	"errors"
	"fmt"
	"reflect"
	"strings"
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/messages/collections"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/arrays"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/empty"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/maps"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/nested"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/sets"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/types"
)

// settable is a form of a packet whose fields are set, with a fn that gets its bytes.
type settable struct {
	name    string
	setters reflect.Value
	bytesOf func() ([]byte, error)

	// native is set for the view of a native value, whose setters only set the field.
	native bool
}

// settablesOf makes a buf, a mut and a view of the native value of the bytes of a struct or a
// message.
//   - With `asViewMut`, each is set through the view mut of the struct.
func settablesOf(t *testing.T, typeName string, b []byte, asViewMut bool) []settable {
	t.Helper()
	f := formsOf[typeName]
	buf, _ := made(t, typeName, call(f.newBuf, reflect.ValueOf(bytes.Clone(b))))
	bufMethods := methods(buf)
	settables := []settable{{"buf", bufMethods, func() ([]byte, error) {
		results := method(bufMethods, "MarshalBinary")
		return results[0].Bytes(), errorOf(results[1])
	}, false}}
	if f.newMut != nil {
		mut, _ := made(t, typeName, call(f.newMut, reflect.ValueOf(bytes.Clone(b))))
		settables = append(settables, settable{"mut", mut, func() ([]byte, error) { return bytes.Clone(mut.Bytes()), nil }, false})
	}
	viewMutOf, ok := viewMutsOf[typeName]
	if !ok {
		return settables
	}
	native, err := codecs[typeName].unmarshal(b)
	if err != nil {
		t.Fatalf("%s: decode: %v", typeName, err)
	}
	view := call(viewMutOf, reflect.ValueOf(native))[0]
	settables = append(settables, settable{"native", view, func() ([]byte, error) {
		return protopacket.Marshal(native.(protopacket.Encodable))
	}, true})
	if asViewMut {
		viewMut := reflect.TypeOf(viewMutOf).Out(0)
		for i := range settables {
			v := reflect.New(viewMut).Elem()
			v.Set(settables[i].setters)
			settables[i].setters = v
		}
	}
	return settables
}

// checkSets calls the setter of each form that has it, and checks that it makes the bytes of the
// expected value.
//   - With no expected value, the setter fails with an index out of range and keeps the bytes.
//   - A setter that can't encode the expected value fails and keeps the bytes, but the one of a
//     native value sets it.
//
// It gets the number of setters called.
func checkSets(t *testing.T, what string, settables []settable, setter string, args []reflect.Value, expected any) int {
	t.Helper()
	var want []byte
	var wantErr error = protopacket.ErrIndexOutOfRange
	if expected != nil {
		want, wantErr = protopacket.Marshal(expected.(protopacket.Encodable))
	}
	calls := 0
	for _, s := range settables {
		m := s.setters.MethodByName(setter)
		if !m.IsValid() {
			continue
		}
		calls++
		name := fmt.Sprintf("%s: %s: %s", what, s.name, setter)
		before, _ := s.bytesOf()
		err := errorOf(m.Call(args)[0])
		got, _ := s.bytesOf()
		switch {
		case expected != nil && wantErr != nil && s.native:
		case expected == nil && !errors.Is(err, protopacket.ErrIndexOutOfRange):
			t.Errorf("%s: %v, want an index out of range", name, err)
		case wantErr != nil && err == nil:
			t.Errorf("%s: no error, want %v", name, wantErr)
		case wantErr != nil && !bytes.Equal(got, before):
			t.Errorf("%s: changed on an error", name)
		case wantErr == nil && err != nil:
			t.Errorf("%s: %v", name, err)
		case wantErr == nil && !bytes.Equal(got, want):
			t.Errorf("%s\n got: %x\nwant: %x", name, got, want)
		}
	}
	return calls
}

// elementsOf gets the list or the array of a field, which is invalid when the field is absent.
//   - With `copied`, the list or the array is copied into the field first, so a change doesn't reach another value.
func elementsOf(field reflect.Value, copied bool) reflect.Value {
	switch field.Kind() {
	case reflect.Pointer:
		if field.IsNil() {
			return reflect.Value{}
		}
		if copied {
			p := reflect.New(field.Type().Elem())
			p.Elem().Set(field.Elem())
			field.Set(p)
		}
		return elementsOf(field.Elem(), copied)
	case reflect.Struct:
		if !field.FieldByName("Valid").Bool() {
			return reflect.Value{}
		}
		return elementsOf(field.FieldByName("Value"), copied)
	case reflect.Slice:
		if copied {
			field.Set(reflect.AppendSlice(reflect.MakeSlice(field.Type(), 0, field.Len()), field))
		}
	}
	return field
}

// withElement gets a copy of the native struct or message with the element of the field set to the value.
func withElement(native any, field, index int, value reflect.Value) any {
	p := reflect.New(reflect.TypeOf(native).Elem())
	p.Elem().Set(reflect.ValueOf(native).Elem())
	elementsOf(p.Elem().Field(field), true).Index(index).Set(value)
	return p.Interface()
}

// TestElementSetters checks the element setters of each form, for each pair of vectors of a type.
//   - Each element of a list or an array of the first is set to the second's element, or to an element of either.
//   - An index before the first element or past the last fails, and so does any index of an absent
//     array.
//   - The element set at an index that fails is one of the vectors, so it is never what fails.
func TestElementSetters(t *testing.T) {
	calls := 0
	for typeName, vectors := range byType(t) {
		c := codecs[typeName]
		for i, first := range vectors {
			for j, second := range vectors {
				a, errA := c.unmarshal(first)
				b, errB := c.unmarshal(second)
				if errA != nil || errB != nil {
					t.Fatalf("%s: decode: %v, %v", typeName, errA, errB)
				}
				if !isPacket(a) {
					continue
				}
				fields := fieldsOf(a)
				for k := range fields.NumField() {
					setter := "Set" + fields.Type().Field(k).Name + "At"
					m := methods(settablesOf(t, typeName, first, false)[0].setters).MethodByName(setter)
					if !m.IsValid() || m.Type().NumIn() != 2 {
						continue
					}
					elements, from := elementsOf(fields.Field(k), false), elementsOf(fieldsOf(b).Field(k), false)
					count := 0
					if elements.IsValid() {
						count = elements.Len()
					}
					for index := -1; index <= count; index++ {
						inRange := index >= 0 && index < count
						value := reflect.Zero(m.Type().In(1))
						switch {
						case from.IsValid() && index >= 0 && index < from.Len():
							value = from.Index(index)
						case count > 0:
							value = elements.Index(0)
						case from.IsValid() && from.Len() > 0:
							value = from.Index(0)
						case !inRange:
							continue
						}
						var expected any
						if inRange {
							expected = withElement(a, k, index, value)
						}
						what := fmt.Sprintf("%s: %d to %d: [%d] = %#v", typeName, i, j, index, value)
						settables := settablesOf(t, typeName, first, false)
						calls += checkSets(t, what, settables, setter, []reflect.Value{reflect.ValueOf(index), value}, expected)
					}
				}
			}
		}
	}
	t.Logf("%d calls", calls)
}

// TestViewMuts checks that the mut and the buf of each struct are its view mut, and that each form
// sets a field through it.
//   - A field of the first of each pair of vectors is set to the second's field, and to its zero
//     value.
func TestViewMuts(t *testing.T) {
	calls := 0
	vectors := byType(t)
	for typeName, viewMutOf := range viewMutsOf {
		f := formsOf[typeName]
		viewMut := reflect.TypeOf(viewMutOf).Out(0)
		if mut := reflect.TypeOf(f.newMut).Out(0); !mut.Implements(viewMut) {
			t.Errorf("%s: %s isn't a %s", typeName, mut, viewMut)
		}
		if buf := reflect.PointerTo(reflect.TypeOf(f.newBuf).Out(0)); !buf.Implements(viewMut) {
			t.Errorf("%s: %s isn't a %s", typeName, buf, viewMut)
		}
		for i, first := range vectors[typeName] {
			for j, second := range vectors[typeName] {
				a, _ := codecs[typeName].unmarshal(first)
				b, _ := codecs[typeName].unmarshal(second)
				for m := range viewMut.NumMethod() {
					setter := viewMut.Method(m)
					if setter.Type.NumIn() != 1 {
						continue
					}
					field, _ := fieldsOf(a).Type().FieldByName(strings.TrimPrefix(setter.Name, "Set"))
					for _, value := range []reflect.Value{fieldsOf(b).FieldByIndex(field.Index), reflect.Zero(field.Type)} {
						what := fmt.Sprintf("%s: %d to %d: %#v", typeName, i, j, value)
						settables := settablesOf(t, typeName, first, true)
						calls += checkSets(t, what, settables, setter.Name, []reflect.Value{value}, with(a, field.Index[0], value))
					}
				}
			}
		}
	}
	t.Logf("%d calls", calls)
}

// moveRight moves a point to the right, whichever form it is in.
func moveRight(point nested.PointViewMut, x uint32) error {
	return point.SetX(x + 1)
}

func TestPointViewMut(t *testing.T) {
	// a fn of the view mut sets the native value, the mut and the buf alike
	native := nested.Point{X: 1, Y: 2}
	b := encode(t, &native)
	mut, err := nested.NewPointMut(bytes.Clone(b))
	must(t, err)
	buf, err := nested.NewPointBuf(bytes.Clone(b))
	must(t, err)
	for _, point := range []nested.PointViewMut{nested.PointViewMutOf(&native), mut, &buf} {
		must(t, moveRight(point, 1))
	}
	expected := nested.Point{X: 2, Y: 2}
	if native != expected {
		t.Fatalf("native: %#v", native)
	}
	checkBuf(t, "buf", &buf, &expected)
	if want := encode(t, &expected); !bytes.Equal(mut, want) {
		t.Fatalf("mut\n got: %x\nwant: %x", []byte(mut), want)
	}
}

// ptr gets a pointer to a copy of the value.
func ptr[T any](value T) *T {
	return &value
}

// arrayFields gets the `ArrayFields` the tests set the elements of.
func arrayFields() arrays.ArrayFields {
	return arrays.ArrayFields{
		One:   [3]float32{1, 2, 3},
		Two:   [2]bool{true, false},
		Three: [2]nested.Point{{X: 1, Y: 2}, {X: 3, Y: 4}},
		Four:  [2][3]byte{{1, 2, 3}, {4, 5, 6}},
		Six:   [][2]uint32{{1, 2}, {3, 4}},
		Seven: [2]string{"a", "bc"},
	}
}

func TestArrayElements(t *testing.T) {
	// an element of an array in the header is set in place by a mut, a view mut and a buf
	expected := arrayFields()
	expected.One[1] = 9
	expected.Two[1] = true
	expected.Three[0] = nested.Point{X: 7, Y: 7}
	expected.Four[1] = [3]byte{}
	b := encode(t, ptr(arrayFields()))
	mut, err := arrays.NewArrayFieldsMut(b)
	must(t, err)
	native := arrayFields()
	buf, err := arrays.ArrayFieldsBufOf(ptr(arrayFields()))
	must(t, err)
	for _, view := range []arrays.ArrayFieldsViewMut{mut, arrays.ArrayFieldsViewMutOf(&native), &buf} {
		must(t, view.SetOneAt(1, 9))
		must(t, view.SetTwoAt(1, true))
		must(t, view.SetThreeAt(0, nested.Point{X: 7, Y: 7}))
		must(t, view.SetFourAt(1, [3]byte{}))
		for _, index := range []int{-1, 3} {
			if err := view.SetOneAt(index, 0); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
				t.Fatalf("index %d: %v", index, err)
			}
		}
	}
	if want := encode(t, &expected); !bytes.Equal(b, want) {
		t.Fatalf("mut\n got: %x\nwant: %x", b, want)
	}
	if !same(reflect.ValueOf(native), reflect.ValueOf(expected)) {
		t.Fatalf("native: %#v", native)
	}
	checkBuf(t, "buf", &buf, &expected)

	// an element of a list or an array in the tail is set by writing the field again
	buf, err = arrays.ArrayFieldsBufOf(ptr(arrayFields()))
	must(t, err)
	must(t, buf.SetSixAt(1, [2]uint32{9, 9}))
	must(t, buf.SetSevenAt(0, "long text"))
	if err := buf.SetSixAt(2, [2]uint32{}); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
		t.Fatal(err)
	}
	if err := buf.SetSevenAt(2, ""); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
		t.Fatal(err)
	}
	expected = arrayFields()
	expected.Six[1] = [2]uint32{9, 9}
	expected.Seven[0] = "long text"
	checkBuf(t, "tail", &buf, &expected)
	_, err = arrays.NewArrayFieldsBuf(buf.Ref())
	must(t, err)
}

func TestOptionalElements(t *testing.T) {
	// an absent array has no elements in any form
	native := arrayFields()
	b := encode(t, &native)
	mut, err := arrays.NewArrayFieldsMut(bytes.Clone(b))
	must(t, err)
	buf, err := arrays.ArrayFieldsBufOf(&native)
	must(t, err)
	for _, view := range []arrays.ArrayFieldsViewMut{mut, arrays.ArrayFieldsViewMutOf(&native), &buf} {
		if err := view.SetFiveAt(0, 1); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
			t.Fatal(err)
		}
	}
	if err := buf.SetEightAt(0, []byte{1}); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
		t.Fatal(err)
	}
	checkBuf(t, "absent", &buf, ptr(arrayFields()))

	// an element of a present array is set in every form
	present := arrayFields()
	present.Five = protopacket.Some([4]uint16{1, 2, 3, 4})
	present.Eight = protopacket.Some([2][]byte{{1}, {2}})
	native = present
	buf, err = arrays.ArrayFieldsBufOf(&present)
	must(t, err)
	for _, view := range []arrays.ArrayFieldsViewMut{arrays.ArrayFieldsViewMutOf(&native), &buf} {
		must(t, view.SetFiveAt(1, 9))
		if err := view.SetFiveAt(4, 9); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
			t.Fatal(err)
		}
	}
	must(t, buf.SetEightAt(0, []byte{7, 7}))
	expected := present
	expected.Five.Value[1] = 9
	expected.Eight.Value[0] = []byte{7, 7}
	checkBuf(t, "present", &buf, &expected)
	if native.Five.Value != [4]uint16{1, 9, 3, 4} {
		t.Fatalf("native: %v", native.Five)
	}

	// an absent map gets its first entry, and a key is never removed from it
	key := protopacket.UUID{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16}
	mapBuf, err := maps.MapFieldsBufOf(&maps.MapFields{})
	must(t, err)
	if removed, err := mapBuf.RemoveSixEntry(key); removed || err != nil {
		t.Fatalf("remove: %v, %v", removed, err)
	}
	must(t, mapBuf.SetSixEntry(key, [2]float32{1, 2}))
	checkBuf(t, "map", &mapBuf, &maps.MapFields{Six: protopacket.Some(map[protopacket.UUID][2]float32{key: {1, 2}})})
	_, err = maps.NewMapFieldsBuf(mapBuf.Ref())
	must(t, err)
}

func TestMapEntries(t *testing.T) {
	native := maps.MapFields{
		One:   map[uint32]uint64{1: 10, 3: 30},
		Two:   map[string]string{"b": "x"},
		Seven: map[uint32]empty.Empty{4: {}},
	}
	buf, err := maps.MapFieldsBufOf(&native)
	must(t, err)

	// a key is added in order, and a key that is there gets the new value
	expected := maps.MapFields{
		One:   map[uint32]uint64{0: 0, 1: 10, 2: 20, 3: 33, 9: ^uint64(0)},
		Two:   map[string]string{"a": "y", "b": "x"},
		Three: map[nested.Point]types.SpecialTypes{{X: 1, Y: 2}: {Two: "v"}},
		Seven: map[uint32]empty.Empty{2: {}, 4: {}},
	}
	for _, entry := range [][2]uint64{{2, 20}, {3, 33}, {0, 0}, {9, ^uint64(0)}} {
		must(t, buf.SetOneEntry(uint32(entry[0]), entry[1]))
	}
	must(t, buf.SetTwoEntry("a", "y"))
	must(t, buf.SetThreeEntry(nested.Point{X: 1, Y: 2}, types.SpecialTypes{Two: "v"}))
	must(t, buf.SetSevenEntry(2, empty.Empty{}))
	checkBuf(t, "set", &buf, &expected)

	// a removed key is gone, and a key that isn't there changes nothing
	for _, key := range []uint32{1, 5} {
		removed, err := buf.RemoveOneEntry(key)
		must(t, err)
		if removed != (key == 1) {
			t.Fatalf("key %d: removed %v", key, removed)
		}
	}
	for _, key := range []string{"a", "b"} {
		if removed, err := buf.RemoveTwoEntry(key); !removed || err != nil {
			t.Fatalf("key %q: %v, %v", key, removed, err)
		}
	}
	delete(expected.One, 1)
	expected.Two = nil
	checkBuf(t, "removed", &buf, &expected)
	_, err = maps.NewMapFieldsBuf(buf.Ref())
	must(t, err)
}

func TestSetElements(t *testing.T) {
	// a buf writes the set again when it changes
	native := sets.SetFields{One: []uint32{1, 7, 256}, Two: []string{"", "a"}, Seven: []empty.Empty{{}}}
	buf, err := sets.SetFieldsBufOf(&native)
	must(t, err)
	changes := []struct {
		change func() (bool, error)
		want   bool
	}{
		{func() (bool, error) { return buf.AddTwoElement("b") }, true},
		{func() (bool, error) { return buf.AddTwoElement("b") }, false},
		{func() (bool, error) { return buf.AddTwoElement("c") }, true},
		{func() (bool, error) { return buf.RemoveTwoElement("c") }, true},
		{func() (bool, error) { return buf.RemoveTwoElement("c") }, false},
		{func() (bool, error) { return buf.RemoveOneElement(7) }, true},
		{func() (bool, error) { return buf.RemoveOneElement(7) }, false},
		{func() (bool, error) { return buf.AddFiveElement([]byte{2}) }, true},
		{func() (bool, error) { return buf.RemoveSevenElement(empty.Empty{}) }, true},
		{func() (bool, error) { return buf.AddEightElement(true) }, true},
		{func() (bool, error) { return buf.AddEightElement(true) }, false},
	}
	for i, c := range changes {
		got, err := c.change()
		must(t, err)
		if got != c.want {
			t.Fatalf("change %d: %v, want %v", i, got, c.want)
		}
	}
	expected := sets.SetFields{One: []uint32{1, 256}, Two: []string{"", "a", "b"}, Five: [][]byte{{2}}, Eight: []bool{true}}
	checkBuf(t, "changed", &buf, &expected)

	// a set value that can't be encoded fails to be added, and is never in the set
	if _, err := buf.AddFiveElement([]byte{1, 1}); err == nil {
		t.Fatal("added a set with a repeated element")
	}
	if removed, err := buf.RemoveFiveElement([]byte{1, 1}); removed || err != nil {
		t.Fatalf("remove: %v, %v", removed, err)
	}

	// an absent set of a buf gets its first element
	uuid := protopacket.UUID{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16}
	buf, err = sets.SetFieldsBufOf(&sets.SetFields{})
	must(t, err)
	if removed, err := buf.RemoveSixElement(uuid); removed || err != nil {
		t.Fatalf("remove: %v, %v", removed, err)
	}
	if added, err := buf.AddSixElement(uuid); !added || err != nil {
		t.Fatalf("add: %v, %v", added, err)
	}
	checkBuf(t, "absent", &buf, &sets.SetFields{Six: protopacket.Some([]protopacket.UUID{uuid})})
}

func TestMessageElements(t *testing.T) {
	buf, err := collections.CollectionsBufOf(&collections.Collections{})
	must(t, err)

	// an absent field has no elements, and an absent map gets its first entry
	if err := buf.SetOneAt(0, 1); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
		t.Fatal(err)
	}
	if err := buf.SetFourAt(0, 1); !errors.Is(err, protopacket.ErrIndexOutOfRange) {
		t.Fatal(err)
	}
	must(t, buf.SetSevenEntry("k", 5))

	must(t, buf.SetOne(protopacket.Some([]uint32{1, 2, 3})))
	must(t, buf.SetOneAt(2, 9))
	must(t, buf.SetTwo(protopacket.Some([]string{"a", "b"})))
	must(t, buf.SetTwoAt(0, "long"))
	must(t, buf.SetThree(protopacket.Some([]collections.Entry{{}})))
	entry := collections.Entry{Key: protopacket.Some("e"), Value: protopacket.Some[uint32](4)}
	must(t, buf.SetThreeAt(0, entry))
	must(t, buf.SetFour(protopacket.Some([3]uint16{1, 2, 3})))
	must(t, buf.SetFourAt(1, 7))
	if added, err := buf.AddTenElement(entry); !added || err != nil {
		t.Fatalf("add: %v, %v", added, err)
	}
	expected := collections.Collections{
		One:   protopacket.Some([]uint32{1, 2, 9}),
		Two:   protopacket.Some([]string{"long", "b"}),
		Three: protopacket.Some([]collections.Entry{entry}),
		Four:  protopacket.Some([3]uint16{1, 7, 3}),
		Seven: protopacket.Some(map[string]uint32{"k": 5}),
		Ten:   protopacket.Some([]collections.Entry{entry}),
	}
	checkBuf(t, "set", &buf, &expected)

	// removing the last entry leaves an empty map
	if removed, err := buf.RemoveSevenEntry("k"); !removed || err != nil {
		t.Fatalf("remove: %v, %v", removed, err)
	}
	expected.Seven = protopacket.Some(map[string]uint32{})
	checkBuf(t, "removed", &buf, &expected)
	_, err = collections.NewCollectionsBuf(buf.Ref())
	must(t, err)
}
