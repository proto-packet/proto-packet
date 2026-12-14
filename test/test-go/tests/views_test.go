package tests

import (
	"testing"

	protopacket "github.com/proto-packet/proto-packet/dep/dep-go"
	"github.com/proto-packet/proto-packet/test/test-go/schema/boxing"
	"github.com/proto-packet/proto-packet/test/test-go/schema/messages/versions"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/arrays"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/lists"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/maps"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/nested"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/sets"
	"github.com/proto-packet/proto-packet/test/test-go/schema/structs/types"
	"github.com/proto-packet/proto-packet/test/test-go/schema/variants/empty_cases"
	"github.com/proto-packet/proto-packet/test/test-go/schema/variants/shapes"
)

func TestStructViewAndViewMut(t *testing.T) {
	value := nested.StructFields{
		One:   nested.Point{X: 1, Y: 2},
		Two:   protopacket.Some(nested.Point{X: 3, Y: 4}),
		Three: types.SpecialTypes{Two: "tail"},
	}
	b, err := value.MarshalBinary()
	if err != nil {
		t.Fatal(err)
	}
	ref, err := nested.NewStructFieldsRef(b)
	if err != nil {
		t.Fatal(err)
	}
	buf, err := nested.StructFieldsBufOf(&value)
	if err != nil {
		t.Fatal(err)
	}
	mutBytes := append([]byte(nil), b...)
	mut, err := nested.NewStructFieldsMut(mutBytes)
	if err != nil {
		t.Fatal(err)
	}

	views := []nested.StructFieldsView{
		nested.StructFieldsViewOf(&value),
		ref.View(),
		buf.View(),
		mut.View(),
	}
	for i, view := range views {
		if view.One().X() != 1 || view.One().Y() != 2 {
			t.Errorf("view %d: one = (%d, %d)", i, view.One().X(), view.One().Y())
		}
		two, ok := view.Two().Get()
		if !ok || two.X() != 3 || two.Y() != 4 {
			t.Errorf("view %d: two = (%v, %v)", i, two, ok)
		}
		if view.Three().Two() != "tail" {
			t.Errorf("view %d: three.two = %q", i, view.Three().Two())
		}
		if view.Four().Valid {
			t.Errorf("view %d: expected absent four", i)
		}
		decoded := view.Decode()
		if decoded.Compare(&value) != 0 {
			t.Errorf("view %d: decode mismatch", i)
		}
	}

	// ViewMut.View() reflects in-place mutations across native, mut and buf.
	nativeCopy := value
	mutCopyBytes := append([]byte(nil), b...)
	mutCopy, err := nested.NewStructFieldsMut(mutCopyBytes)
	if err != nil {
		t.Fatal(err)
	}
	bufCopy, err := nested.StructFieldsBufOf(&value)
	if err != nil {
		t.Fatal(err)
	}
	viewMuts := []nested.StructFieldsViewMut{
		nested.StructFieldsViewMutOf(&nativeCopy),
		mutCopy,
		&bufCopy,
	}
	for i, vm := range viewMuts {
		if vm.View().One().X() != 1 {
			t.Errorf("viewMut %d: before X = %d", i, vm.View().One().X())
		}
		if err := vm.SetOne(nested.Point{X: 9, Y: 10}); err != nil {
			t.Fatalf("viewMut %d: SetOne: %v", i, err)
		}
		if vm.View().One().X() != 9 || vm.View().One().Y() != 10 {
			t.Errorf("viewMut %d: after = (%d, %d)", i, vm.View().One().X(), vm.View().One().Y())
		}
	}
}

func TestCollectionsView(t *testing.T) {
	listVal := lists.ListFields{
		One:   []uint32{10, 20, 30},
		Two:   []bool{true, false},
		Three: []string{"alpha", "beta"},
		Four:  []nested.Point{{X: 1, Y: 2}},
		Five:  []types.SpecialTypes{{Two: "item"}},
		Six:   [][]byte{{1, 2}, {3}},
		Seven: protopacket.Some([]uint16{7, 8}),
	}
	listBuf, err := lists.ListFieldsBufOf(&listVal)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []lists.ListFieldsView{lists.ListFieldsViewOf(&listVal), listBuf.View()} {
		if view.One().Len() != 3 || view.One().At(1) != 20 {
			t.Errorf("list %d: one mismatch", i)
		}
		if view.Two().Len() != 2 || !view.Two().At(0) || view.Two().At(1) {
			t.Errorf("list %d: two mismatch", i)
		}
		if view.Three().At(0) != "alpha" || view.Four().At(0).Y() != 2 {
			t.Errorf("list %d: three/four mismatch", i)
		}
		if view.Five().At(0).Two() != "item" {
			t.Errorf("list %d: five mismatch", i)
		}
		if view.Six().Len() != 2 || len(view.Six().At(0)) != 2 {
			t.Errorf("list %d: six mismatch", i)
		}
		seven, ok := view.Seven().Get()
		if !ok || seven.At(1) != 8 {
			t.Errorf("list %d: seven mismatch", i)
		}
	}

	arrVal := arrays.ArrayFields{
		One:   [3]float32{1, 2, 3},
		Two:   [2]bool{false, true},
		Three: [2]nested.Point{{X: 4, Y: 5}, {X: 6, Y: 7}},
		Four:  [2][3]byte{{1, 2, 3}, {4, 5, 6}},
		Six:   [][2]uint32{{9, 8}},
		Seven: [2]string{"x", "yz"},
	}
	arrBuf, err := arrays.ArrayFieldsBufOf(&arrVal)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []arrays.ArrayFieldsView{arrays.ArrayFieldsViewOf(&arrVal), arrBuf.View()} {
		if view.One().At(2) != 3 || !view.Two().At(1) || view.Three().At(1).X() != 6 {
			t.Errorf("array %d: header mismatch", i)
		}
		if view.Four().At(1)[0] != 4 || view.Six().At(0).At(0) != 9 || view.Seven().At(1) != "yz" {
			t.Errorf("array %d: nested mismatch", i)
		}
	}

	setVal := sets.SetFields{
		One:   []uint32{1, 3, 5},
		Two:   []string{"a", "b"},
		Three: []nested.Point{{X: 1, Y: 1}},
		Eight: []bool{false, true},
	}
	setBuf, err := sets.SetFieldsBufOf(&setVal)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []sets.SetFieldsView{sets.SetFieldsViewOf(&setVal), setBuf.View()} {
		if view.One().Len() != 3 || !view.One().Contains(3) || view.One().Contains(2) {
			t.Errorf("set %d: one mismatch", i)
		}
		if !view.Two().Contains("b") || view.Two().Contains("c") {
			t.Errorf("set %d: two mismatch", i)
		}
		if !view.Three().Contains(nested.Point{X: 1, Y: 1}) {
			t.Errorf("set %d: three mismatch", i)
		}
	}

	mapVal := maps.MapFields{
		One:   map[uint32]uint64{1: 10, 2: 20},
		Two:   map[string]string{"k1": "v1", "k2": "v2"},
		Three: map[nested.Point]types.SpecialTypes{{X: 1, Y: 2}: {Two: "val"}},
		Four:  []protopacket.Entry[[]byte, []string]{{Key: []byte{1, 2}, Value: []string{"a", "b"}}},
		Five:  map[uint8]map[uint8]bool{1: {2: true}},
	}
	mapBuf, err := maps.MapFieldsBufOf(&mapVal)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []maps.MapFieldsView{maps.MapFieldsViewOf(&mapVal), mapBuf.View()} {
		if v, ok := view.One().Get(2); !ok || v != 20 {
			t.Errorf("map %d: one.Get(2) = (%d, %v)", i, v, ok)
		}
		if _, ok := view.One().Get(9); ok {
			t.Errorf("map %d: unexpected key 9", i)
		}
		if v, ok := view.Two().Get("k1"); !ok || v != "v1" {
			t.Errorf("map %d: two.Get(k1) = (%q, %v)", i, v, ok)
		}
		if v, ok := view.Three().Get(nested.Point{X: 1, Y: 2}); !ok || v.Two() != "val" {
			t.Errorf("map %d: three mismatch", i)
		}
		if v, ok := view.Four().Get([]byte{1, 2}); !ok || v.Len() != 2 || v.At(1) != "b" {
			t.Errorf("map %d: four mismatch", i)
		}
		if inner, ok := view.Five().Get(1); !ok {
			t.Errorf("map %d: five missing outer key", i)
		} else if bVal, ok := inner.Get(2); !ok || !bVal {
			t.Errorf("map %d: five inner mismatch", i)
		}
	}
}

func TestMessageAndVariantView(t *testing.T) {
	v2 := versions.VersionTwo{
		Id:    protopacket.Some(uint32(42)),
		Name:  protopacket.Some("msg"),
		Score: protopacket.Some(float32(2.5)),
	}
	b, err := v2.MarshalBinary()
	if err != nil {
		t.Fatal(err)
	}
	var v1 versions.VersionOne
	if err := v1.UnmarshalBinary(b); err != nil {
		t.Fatal(err)
	}
	v1Ref, err := versions.NewVersionOneRef(b)
	if err != nil {
		t.Fatal(err)
	}
	v1Buf, err := versions.VersionOneBufOf(&v1)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []versions.VersionOneView{
		versions.VersionOneViewOf(&v1),
		v1Ref.View(),
		v1Buf.View(),
	} {
		if id, ok := view.Id().Get(); !ok || id != 42 {
			t.Errorf("msg %d: id = (%d, %v)", i, id, ok)
		}
		if name, ok := view.Name().Get(); !ok || name != "msg" {
			t.Errorf("msg %d: name = (%q, %v)", i, name, ok)
		}
		if len(view.UnknownFields()) != 1 {
			t.Errorf("msg %d: unknown count = %d", i, len(view.UnknownFields()))
		}
	}

	var shape shapes.Shape = &shapes.ShapeSquare{Value: nested.Point{X: 3, Y: 4}}
	shapeBytes, err := protopacket.MarshalVariant(shape)
	if err != nil {
		t.Fatal(err)
	}
	shapeRef, err := shapes.NewShapeRef(shapeBytes)
	if err != nil {
		t.Fatal(err)
	}
	shapeBuf, err := shapes.ShapeBufOf(shape)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []shapes.ShapeView{
		shapes.ShapeViewOf(shape),
		shapeRef.View(),
		shapeBuf.View(),
	} {
		if view.Tag() != 2 {
			t.Errorf("shape %d: tag = %d", i, view.Tag())
		}
		if _, ok := view.Circle(); ok {
			t.Errorf("shape %d: unexpected circle", i)
		}
		sq, ok := view.Square()
		if !ok || sq.X() != 3 || sq.Y() != 4 {
			t.Errorf("shape %d: square mismatch", i)
		}
	}

	var stop empty_cases.Signal = &empty_cases.SignalStop{}
	stopBuf, err := empty_cases.SignalBufOf(stop)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []empty_cases.SignalView{
		empty_cases.SignalViewOf(stop),
		stopBuf.View(),
	} {
		if view.Tag() != 2 || view.Start() || !view.Stop() {
			t.Errorf("signal %d: mismatch", i)
		}
	}
}

func TestBoxedAndRecursiveView(t *testing.T) {
	boxed := boxing.BoxedFields{
		One:  &boxing.Point{X: 7, Y: 8},
		Two:  &boxing.Point{X: 9, Y: 10},
		Five: boxing.ColorRed,
	}
	boxedBuf, err := boxing.BoxedFieldsBufOf(&boxed)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []boxing.BoxedFieldsView{
		boxing.BoxedFieldsViewOf(&boxed),
		boxedBuf.View(),
	} {
		if view.One().X() != 7 || view.One().Y() != 8 {
			t.Errorf("boxed %d: one mismatch", i)
		}
		two, ok := view.Two().Get()
		if !ok || two.Y() != 10 {
			t.Errorf("boxed %d: two mismatch", i)
		}
	}

	tree := lists.Tree{
		Value:    1,
		Children: []lists.Tree{{Value: 2}, {Value: 3}},
	}
	treeBuf, err := lists.TreeBufOf(&tree)
	if err != nil {
		t.Fatal(err)
	}
	for i, view := range []lists.TreeView{lists.TreeViewOf(&tree), treeBuf.View()} {
		if view.Value() != 1 || view.Children().Len() != 2 || view.Children().At(1).Value() != 3 {
			t.Errorf("tree %d: mismatch", i)
		}
	}
}
