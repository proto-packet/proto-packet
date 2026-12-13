use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::DefaultBodyLimit;
use axum::http::request::Parts;
use axum::http::{Request, StatusCode};
use proto_packet::build::{List, Map, Set};
use proto_packet::io::{
    ArrayRef, ArrayView, BigIntRef, BitsetRef, ListRef, ListView, MAX_NESTED_LEVELS, MapRef,
    MapView, SetRef, SetView, Source, decode, encode_to_vec,
};
use proto_packet::message::MessageRef;
use proto_packet::service::{
    Authorize, ClientError, Format, HttpTransport, LocalTransport, ServiceError,
    ServiceErrorReason, Transport, authorized_router, router,
};
use proto_packet::types::{
    BigInt, Bitset, Fixed64, Fixed128, Float16, Float128, Probability8, Probability16,
    Probability32,
};
use proto_packet::variant::VariantRef;
use proto_packet_test::levels::messages::{Vine, VineBuf, VineRef, VineView};
use proto_packet_test::messages::collections::{
    Collections, CollectionsBuf, CollectionsBuilder, Entry, EntryBuf, EntryBuilder, EntryRef,
    EntryView,
};
use proto_packet_test::numbers::big_ints::{
    BigIntCase, BigIntCaseBuf, BigIntFields, BigIntFieldsBuf, BigIntFieldsBuilder, BigIntMessage,
    BigIntMessageBuf, BigIntMessageBuilder,
};
use proto_packet_test::numbers::fixed::{
    FixedCase, FixedCaseBuf, FixedFields, FixedFieldsBuf, FixedFieldsBuilder, FixedMessageBuf,
    FixedMessageBuilder, Prices,
};
use proto_packet_test::numbers::floats::{
    FloatCase, FloatCaseBuf, FloatFields, FloatFieldsBuf, FloatFieldsBuilder, FloatMessage,
    FloatMessageBuf, FloatMessageBuilder, Halves, Quads,
};
use proto_packet_test::numbers::probabilities::{
    Odds, ProbabilityCase, ProbabilityCaseBuf, ProbabilityFields, ProbabilityFieldsBuf,
    ProbabilityFieldsBuilder, ProbabilityMessage, ProbabilityMessageBuf, ProbabilityMessageBuilder,
};
use proto_packet_test::services::{
    GreetRequest, GreetResponse, Greeter, GreeterClient, GreeterService, Names, NamesClient,
    NamesService,
};
use proto_packet_test::structs::arrays::{
    ArrayFields, ArrayFieldsBuf, ArrayFieldsMut, ArrayFieldsView, ArrayFieldsViewMut,
};
use proto_packet_test::structs::bitsets::{BitsetFields, BitsetFieldsBuf};
use proto_packet_test::structs::lists::{
    ListFields, ListFieldsBuf, Tree, TreeBuf, TreeRef, TreeView,
};
use proto_packet_test::structs::maps::{MapFieldsBuf, MapFieldsBuilder};
use proto_packet_test::structs::nested::{Point, PointBuf, PointMut, PointRef, PointView};
use proto_packet_test::structs::sets::{SetFields, SetFieldsBuf, SetFieldsBuilder};
use proto_packet_test::variants::fields::{VariantMessage, VariantMessageBuf};
use proto_packet_test::variants::shapes::{Shape, ShapeBuf, ShapeRef, ShapeView};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};
use tower::ServiceExt;

/// Polls a future that finishes without yielding.
fn run<F>(future: F) -> F::Output
where
    F: Future,
{
    let waker: Waker = Waker::noop().clone();
    let mut context: Context<'_> = Context::from_waker(&waker);
    match pin!(future).poll(&mut context) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("expected a ready future"),
    }
}

/// Creates a nested `Tree` of the given `depth`.
fn make_tree(depth: usize) -> Tree {
    let mut tree: Tree = Tree::new(depth as u32, Vec::new());
    for level in (1..depth).rev() {
        tree = Tree::new(level as u32, vec![tree]);
    }
    tree
}

/// Creates a nested `Vine` of the given `depth`.
fn make_vine(depth: usize) -> Vine {
    let mut vine: Vine = Vine::default().with_length(Some(depth as u32));
    for level in (1..depth).rev() {
        vine = Vine::default()
            .with_length(Some(level as u32))
            .with_next(Some(Box::new(vine)));
    }
    vine
}

#[test]
fn borrowed_source_forms_and_depth_limits() {
    // Struct Ref, Mut, Buf, and View implement Source without decoding.
    let point: Point = Point::new(7, 11);
    let mut point_bytes: Vec<u8> = point.encode_to_vec().unwrap();
    let point_ref: PointRef<'_> = PointRef::new(&point_bytes).unwrap();
    let point_buf: PointBuf = PointBuf::from(&point);
    let point_view_encoded: PointView<'_> = PointView::from(point_ref);
    let point_view_native: PointView<'_> = PointView::from(&point);
    assert_eq!(point_ref.source_bytes(), Some(point_bytes.as_slice()));
    assert_eq!(point_buf.source_bytes(), Some(point_bytes.as_slice()));
    assert_eq!(
        point_view_encoded.source_bytes(),
        Some(point_bytes.as_slice())
    );
    assert_eq!(point_view_native.source_bytes(), None);
    assert_eq!(encode_to_vec(&point_ref).unwrap(), point_bytes);
    assert_eq!(encode_to_vec(&point_buf).unwrap(), point_bytes);
    assert_eq!(encode_to_vec(&point_view_encoded).unwrap(), point_bytes);
    assert_eq!(encode_to_vec(&point_view_native).unwrap(), point_bytes);
    {
        let point_mut: PointMut<'_> = PointMut::new(&mut point_bytes).unwrap();
        assert_eq!(point_mut.source_bytes(), Some(point_mut.as_bytes()));
        assert_eq!(
            encode_to_vec(&point_mut).unwrap(),
            point.encode_to_vec().unwrap()
        );
    }

    // Message and Variant Ref, Buf, and View implement Source.
    let entry: Entry = Entry::default()
        .with_key(Some("k".to_string()))
        .with_value(Some(42));
    let entry_buf: EntryBuf = EntryBuf::try_from(&entry).unwrap();
    let entry_ref: EntryRef<'_> = entry_buf.as_ref();
    let entry_view: EntryView<'_> = EntryView::from(entry_ref);
    assert_eq!(entry_ref.source_bytes(), Some(entry_buf.as_bytes()));
    assert_eq!(entry_buf.source_bytes(), Some(entry_buf.as_bytes()));
    assert_eq!(entry_view.source_bytes(), Some(entry_buf.as_bytes()));

    let mut collections_buf: CollectionsBuf =
        CollectionsBuf::try_from(&Collections::default()).unwrap();
    collections_buf
        .set_three(&[entry_ref, entry_ref][..])
        .unwrap();
    collections_buf.set_three_at(1, &entry_buf).unwrap();
    collections_buf.set_three_at(0, &entry_view).unwrap();
    assert_eq!(
        collections_buf.decode().three(),
        Some(&[entry.clone(), entry.clone()][..])
    );

    // Map and Set element setters accept generic Source (Ref, Buf, View, Builder, &str, &String).
    collections_buf
        .set_eight_entry(&entry_ref, &entry_buf)
        .unwrap();
    assert_eq!(
        collections_buf
            .as_ref()
            .eight()
            .unwrap()
            .get(&entry)
            .unwrap()
            .decode(),
        entry
    );
    assert_eq!(collections_buf.remove_eight_entry(&entry_view), Ok(true));
    assert_eq!(collections_buf.add_ten_element(&entry_ref), Ok(true));
    assert_eq!(collections_buf.add_ten_element(&entry_buf), Ok(false));
    assert_eq!(collections_buf.remove_ten_element(&entry_view), Ok(true));

    // Variant Ref, Buf, and View implement Source.
    let shape: Shape = Shape::Circle(5);
    let shape_buf: ShapeBuf = ShapeBuf::try_from(&shape).unwrap();
    let shape_ref: ShapeRef<'_> = shape_buf.as_ref();
    let shape_view: ShapeView<'_> = ShapeView::from(shape_ref);
    let mut vm_buf: VariantMessageBuf =
        VariantMessageBuf::try_from(&VariantMessage::default()).unwrap();
    vm_buf.set_one(&shape_ref).unwrap();
    assert_eq!(vm_buf.decode().one(), Some(&shape));
    vm_buf.set_one(&shape_buf).unwrap();
    vm_buf.set_one(&shape_view).unwrap();
    assert_eq!(vm_buf.decode().one(), Some(&shape));

    // BigIntRef, BitsetRef, ListRef/View, ArrayRef/View, SetRef/View, MapRef/View implement Source.
    let big: BigInt = BigInt::from_text("-123456789012345678901234567890").unwrap();
    let big_ref: BigIntRef<'_> = big.as_encoded();
    assert_eq!(big_ref.source_bytes(), Some(big.as_bytes()));
    assert_eq!(
        encode_to_vec(&big_ref).unwrap(),
        encode_to_vec(&big).unwrap()
    );

    let bitset: Bitset = [true, false, true, true, false, false, true, false, true]
        .as_slice()
        .into();
    let bitset_ref: BitsetRef<'_> = bitset.as_encoded();
    assert_eq!(bitset.source_bytes(), Some(bitset.as_bytes()));
    assert_eq!(bitset_ref.source_bytes(), Some(bitset.as_bytes()));
    assert_eq!(
        encode_to_vec(&bitset_ref).unwrap(),
        encode_to_vec(&bitset).unwrap()
    );

    let list_bytes: Vec<u8> =
        encode_to_vec(&vec!["alpha".to_string(), "beta".to_string()]).unwrap();
    let list_ref: ListRef<'_, String> = ListRef::new(&list_bytes).unwrap();
    let list_view: ListView<'_, String> = ListView::from(list_ref);
    assert_eq!(encode_to_vec(&list_ref).unwrap(), list_bytes);
    assert_eq!(encode_to_vec(&list_view).unwrap(), list_bytes);

    let array_bytes: Vec<u8> = encode_to_vec(&["x".to_string(), "yz".to_string()]).unwrap();
    let array_ref: ArrayRef<'_, String, 2> = ArrayRef::new(&array_bytes).unwrap();
    let array_view: ArrayView<'_, String, 2> = ArrayView::from(array_ref);
    assert_eq!(encode_to_vec(&array_ref).unwrap(), array_bytes);
    assert_eq!(encode_to_vec(&array_view).unwrap(), array_bytes);

    let set_val: BTreeSet<String> = BTreeSet::from(["a".to_string(), "b".to_string()]);
    let set_bytes: Vec<u8> = encode_to_vec(&set_val).unwrap();
    let set_ref: SetRef<'_, String> = SetRef::new(&set_bytes).unwrap();
    let set_view: SetView<'_, String> = SetView::from(set_ref);
    assert_eq!(encode_to_vec(&set_ref).unwrap(), set_bytes);
    assert_eq!(encode_to_vec(&set_view).unwrap(), set_bytes);

    let map_val: BTreeMap<String, u32> =
        BTreeMap::from([("a".to_string(), 1), ("b".to_string(), 2)]);
    let map_bytes: Vec<u8> = encode_to_vec(&map_val).unwrap();
    let map_ref: MapRef<'_, String, u32> = MapRef::new(&map_bytes).unwrap();
    let map_view: MapView<'_, String, u32> = MapView::from(map_ref);
    assert_eq!(encode_to_vec(&map_ref).unwrap(), map_bytes);
    assert_eq!(encode_to_vec(&map_view).unwrap(), map_bytes);

    // Counted depth limits remain enforced when embedding max-depth borrowed Ref, Buf, View, and collections.
    let deep_tree: Tree = make_tree(MAX_NESTED_LEVELS);
    let deep_tree_buf: TreeBuf = TreeBuf::try_from(&deep_tree).unwrap();
    let deep_tree_ref: TreeRef<'_> = deep_tree_buf.as_ref();
    let deep_tree_view: TreeView<'_> = TreeView::from(deep_tree_ref);
    let mut parent_tree: TreeBuf = TreeBuf::try_from(&make_tree(1)).unwrap();
    assert_eq!(
        parent_tree.set_children(&[deep_tree_ref][..]),
        Err(proto_packet::Error::NestedTooDeep)
    );
    assert_eq!(
        parent_tree.set_children(&[deep_tree_view][..]),
        Err(proto_packet::Error::NestedTooDeep)
    );
    assert_eq!(
        parent_tree.set_children(&[deep_tree_buf.clone()][..]),
        Err(proto_packet::Error::NestedTooDeep)
    );
    let deep_list_bytes: Vec<u8> = encode_to_vec(&vec![deep_tree.clone()]).unwrap();
    let deep_list_ref: ListRef<'_, Tree> = ListRef::new(&deep_list_bytes).unwrap();
    assert_eq!(
        parent_tree.set_children(&deep_list_ref),
        Err(proto_packet::Error::NestedTooDeep)
    );

    // Depth 63 succeeds as a child inside an outer Tree.
    let ok_tree: Tree = make_tree(MAX_NESTED_LEVELS - 1);
    let ok_tree_buf: TreeBuf = TreeBuf::try_from(&ok_tree).unwrap();
    parent_tree
        .set_children(&[ok_tree_buf.as_ref()][..])
        .unwrap();
    assert_eq!(parent_tree.decode().children(), &[ok_tree]);

    // Same depth enforcement for recursive messages (VineRef / VineBuf / VineView).
    let deep_vine: Vine = make_vine(MAX_NESTED_LEVELS);
    let deep_vine_buf: VineBuf = VineBuf::try_from(&deep_vine).unwrap();
    let deep_vine_ref: VineRef<'_> = deep_vine_buf.as_ref();
    let deep_vine_view: VineView<'_> = VineView::from(deep_vine_ref);
    let mut parent_vine: VineBuf = VineBuf::try_from(&Vine::default()).unwrap();
    assert_eq!(
        parent_vine.set_next(&deep_vine_ref),
        Err(proto_packet::Error::NestedTooDeep)
    );
    assert_eq!(
        parent_vine.set_next(&deep_vine_view),
        Err(proto_packet::Error::NestedTooDeep)
    );
    assert_eq!(
        parent_vine.set_next(&deep_vine_buf),
        Err(proto_packet::Error::NestedTooDeep)
    );
    let ok_vine: Vine = make_vine(MAX_NESTED_LEVELS - 1);
    let ok_vine_buf: VineBuf = VineBuf::try_from(&ok_vine).unwrap();
    parent_vine.set_next(&ok_vine_buf.as_ref()).unwrap();
    assert_eq!(parent_vine.decode().next(), Some(&ok_vine));
}

#[test]
fn ref_traits_lookups_and_iterators() {
    // Unconditional Send + Sync on collection refs even with !Send/!Sync marker parameters.
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ListRef<'_, Cell<u8>>>();
    assert_send_sync::<ArrayRef<'_, Cell<u8>, 4>>();
    assert_send_sync::<SetRef<'_, Cell<u8>>>();
    assert_send_sync::<MapRef<'_, Cell<u8>, *const ()>>();

    // Default and AsRef<[u8]> on runtime refs.
    assert!(ListRef::<u32>::default().is_empty());
    assert!(SetRef::<u32>::default().is_empty());
    assert!(MapRef::<u32, u32>::default().is_empty());
    assert!(MessageRef::default().is_empty());
    assert!(BitsetRef::default().is_empty());
    let empty: &[u8] = &[];
    assert_eq!(ListRef::<u32>::default().as_ref(), empty);
    assert_eq!(SetRef::<u32>::default().as_ref(), empty);
    assert_eq!(MapRef::<u32, u32>::default().as_ref(), empty);
    assert_eq!(MessageRef::default().as_ref(), empty);
    assert_eq!(BitsetRef::default().as_ref(), empty);
    assert_eq!(BigIntRef::default().as_ref(), empty);

    let variant_bytes: Vec<u8> = Shape::Circle(3).encode_to_vec().unwrap();
    let variant_ref: VariantRef<'_> = VariantRef::new(&variant_bytes).unwrap();
    assert_eq!(variant_ref.as_ref(), variant_bytes.as_slice());

    // Ord on collection refs matches native Ord.
    let list_a_bytes: Vec<u8> = encode_to_vec(&vec![1u32, 2]).unwrap();
    let list_b_bytes: Vec<u8> = encode_to_vec(&vec![1u32, 3]).unwrap();
    let list_a: ListRef<'_, u32> = ListRef::new(&list_a_bytes).unwrap();
    let list_b: ListRef<'_, u32> = ListRef::new(&list_b_bytes).unwrap();
    assert!(list_a < list_b);

    let arr_a_bytes: Vec<u8> = encode_to_vec(&[1u32, 2]).unwrap();
    let arr_b_bytes: Vec<u8> = encode_to_vec(&[1u32, 3]).unwrap();
    let arr_a: ArrayRef<'_, u32, 2> = ArrayRef::new(&arr_a_bytes).unwrap();
    let arr_b: ArrayRef<'_, u32, 2> = ArrayRef::new(&arr_b_bytes).unwrap();
    assert!(arr_a < arr_b);
    assert_eq!(arr_a.as_ref(), arr_a_bytes.as_slice());

    let set_a_bytes: Vec<u8> = encode_to_vec(&BTreeSet::from([1u32, 2])).unwrap();
    let set_b_bytes: Vec<u8> = encode_to_vec(&BTreeSet::from([1u32, 3])).unwrap();
    assert!(SetRef::<u32>::new(&set_a_bytes).unwrap() < SetRef::<u32>::new(&set_b_bytes).unwrap());

    let map_a_bytes: Vec<u8> = encode_to_vec(&BTreeMap::from([(1u32, 10u32)])).unwrap();
    let map_b_bytes: Vec<u8> = encode_to_vec(&BTreeMap::from([(1u32, 20u32)])).unwrap();
    assert!(
        MapRef::<u32, u32>::new(&map_a_bytes).unwrap()
            < MapRef::<u32, u32>::new(&map_b_bytes).unwrap()
    );

    // Lookup for [u8], BigIntRef, and BitsetRef.
    let bytes_map_val: BTreeMap<Vec<u8>, u32> =
        BTreeMap::from([(vec![1u8, 2], 10), (vec![3u8, 4, 5], 20)]);
    let bytes_map_enc: Vec<u8> = encode_to_vec(&bytes_map_val).unwrap();
    let bytes_map_ref: MapRef<'_, Vec<u8>, u32> = MapRef::new(&bytes_map_enc).unwrap();
    assert!(bytes_map_ref.contains_key([1u8, 2].as_slice()));
    assert!(!bytes_map_ref.contains_key([9u8].as_slice()));
    assert_eq!(bytes_map_ref.get([3u8, 4, 5].as_slice()), Some(20));
    let bytes_set_enc: Vec<u8> =
        encode_to_vec(&BTreeSet::from([vec![1u8, 2], vec![3u8, 4]])).unwrap();
    let bytes_set_ref: SetRef<'_, Vec<u8>> = SetRef::new(&bytes_set_enc).unwrap();
    assert!(bytes_set_ref.contains([1u8, 2].as_slice()));
    assert!(!bytes_set_ref.contains([2u8].as_slice()));

    let b1: BigInt = BigInt::from_text("-50").unwrap();
    let b2: BigInt = BigInt::from_text("50").unwrap();
    let b3: BigInt = BigInt::from_text("99").unwrap();
    let big_map_enc: Vec<u8> =
        encode_to_vec(&BTreeMap::from([(b1.clone(), 1u8), (b2.clone(), 2u8)])).unwrap();
    let big_map_ref: MapRef<'_, BigInt, u8> = MapRef::new(&big_map_enc).unwrap();
    assert!(big_map_ref.contains_key(&b1.as_encoded()));
    assert!(!big_map_ref.contains_key(&b3.as_encoded()));
    assert_eq!(big_map_ref.get(&b2.as_encoded()), Some(2));
    assert!(big_map_ref.contains_key_ref(b1.as_encoded()));
    assert!(!big_map_ref.contains_key_ref(b3.as_encoded()));

    let bs1: Bitset = [false, true].as_slice().into();
    let bs2: Bitset = [true, false].as_slice().into();
    let bs3: Bitset = [true, true].as_slice().into();
    let bs_map_enc: Vec<u8> =
        encode_to_vec(&BTreeMap::from([(bs1.clone(), 7u8), (bs2.clone(), 8u8)])).unwrap();
    let bs_map_ref: MapRef<'_, Bitset, u8> = MapRef::new(&bs_map_enc).unwrap();
    assert!(bs_map_ref.contains_key(&bs1.as_encoded()));
    assert!(!bs_map_ref.contains_key(&bs3.as_encoded()));
    assert_eq!(bs_map_ref.get(&bs2.as_encoded()), Some(8));

    // MapRef::values(), MapView::contains_key, and MessageRef::get().
    let map_val: BTreeMap<String, u32> = BTreeMap::from([
        ("a".to_string(), 10),
        ("b".to_string(), 20),
        ("c".to_string(), 30),
        ("d".to_string(), 40),
    ]);
    let map_enc: Vec<u8> = encode_to_vec(&map_val).unwrap();
    let map_ref: MapRef<'_, String, u32> = MapRef::new(&map_enc).unwrap();
    assert_eq!(map_ref.values().collect::<Vec<u32>>(), vec![10, 20, 30, 40]);
    assert_eq!(
        map_ref.values().rev().collect::<Vec<u32>>(),
        vec![40, 30, 20, 10]
    );
    assert_eq!(map_ref.values().nth(2), Some(30));
    assert_eq!(map_ref.values().nth_back(1), Some(30));
    let map_view_enc: MapView<'_, String, u32> = MapView::from(map_ref);
    let map_view_nat: MapView<'_, String, u32> = MapView::from(&map_val);
    assert!(map_view_enc.contains_key("b"));
    assert!(!map_view_enc.contains_key("z"));
    assert!(map_view_nat.contains_key("b"));
    assert!(!map_view_nat.contains_key("z"));

    // DoubleEndedIterator, FusedIterator, and O(1) nth/nth_back across iterators.
    let mut map_iter = map_ref.iter();
    assert_eq!(map_iter.next(), Some(("a", 10)));
    assert_eq!(map_iter.next_back(), Some(("d", 40)));
    assert_eq!(map_iter.nth(1), Some(("c", 30)));
    assert_eq!(map_iter.next(), None);
    assert_eq!(map_iter.next_back(), None);

    let list_u32_enc: Vec<u8> = encode_to_vec(&vec![10u32, 20, 30, 40, 50]).unwrap();
    let mut list_iter = ListRef::<u32>::new(&list_u32_enc).unwrap().iter();
    assert_eq!(list_iter.nth(1), Some(20));
    assert_eq!(list_iter.nth_back(1), Some(40));
    assert_eq!(list_iter.next(), Some(30));
    assert_eq!(list_iter.next(), None);
    assert_eq!(list_iter.next_back(), None);

    let arr_enc: Vec<u8> = encode_to_vec(&[1u16, 2, 3, 4]).unwrap();
    let arr_ref: ArrayRef<'_, u16, 4> = ArrayRef::new(&arr_enc).unwrap();
    let mut arr_iter = arr_ref.iter();
    assert_eq!(arr_iter.nth_back(1), Some(3));
    assert_eq!(arr_iter.nth(1), Some(2));
    assert_eq!(arr_iter.next(), None);
    assert_eq!(arr_iter.next_back(), None);

    let list_vec: Vec<u32> = vec![1, 2, 3, 4];
    let list_vec_enc: Vec<u8> = encode_to_vec(&list_vec).unwrap();
    for view in [
        ListView::from(list_vec.as_slice()),
        ListView::from(ListRef::<u32>::new(&list_vec_enc).unwrap()),
    ] {
        let mut iter = view.iter();
        assert_eq!(iter.nth(1), Some(2));
        assert_eq!(iter.nth_back(0), Some(4));
        assert_eq!(iter.next(), Some(3));
        assert_eq!(iter.next(), None);
        assert_eq!(iter.next_back(), None);
    }

    let arr_native: [u16; 4] = [1, 2, 3, 4];
    for view in [ArrayView::from(&arr_native), ArrayView::from(arr_ref)] {
        let mut iter = view.iter();
        assert_eq!(iter.nth(2), Some(3));
        assert_eq!(iter.next_back(), Some(4));
        assert_eq!(iter.next(), None);
    }

    let set_native: BTreeSet<u32> = BTreeSet::from([1, 2, 3]);
    let set_enc: Vec<u8> = encode_to_vec(&set_native).unwrap();
    for view in [
        SetView::from(&set_native),
        SetView::from(SetRef::<u32>::new(&set_enc).unwrap()),
    ] {
        assert_eq!(view.iter().rev().collect::<Vec<u32>>(), vec![3, 2, 1]);
    }
    for view in [map_view_nat, map_view_enc] {
        assert_eq!(
            view.iter().rev().collect::<Vec<(&str, u32)>>(),
            vec![("d", 40), ("c", 30), ("b", 20), ("a", 10)]
        );
    }

    // BitsetRef::iter() DoubleEndedIterator + FusedIterator.
    let bs_bits: [bool; 5] = [true, false, true, true, false];
    let bs: Bitset = bs_bits.as_slice().into();
    assert_eq!(
        bs.as_encoded().iter().rev().collect::<Vec<bool>>(),
        vec![false, true, true, false, true]
    );

    // MessageRef::get(index) and MessageIter DoubleEnded + nth/nth_back.
    let entry_enc: Vec<u8> = Entry::default()
        .with_key(Some("hello".to_string()))
        .with_value(Some(99))
        .encode_to_vec()
        .unwrap();
    let msg_ref: MessageRef<'_> = MessageRef::new(&entry_enc).unwrap();
    assert_eq!(msg_ref.get(0).map(|f| f.tag()), Some(1));
    assert_eq!(msg_ref.get(1).map(|f| f.tag()), Some(2));
    assert_eq!(msg_ref.get(2), None);
    let mut msg_iter = msg_ref.iter();
    assert_eq!(msg_iter.next_back().map(|f| f.tag()), Some(2));
    assert_eq!(msg_iter.next().map(|f| f.tag()), Some(1));
    assert_eq!(msg_iter.next(), None);
    assert_eq!(msg_iter.next_back(), None);
}

#[test]
fn message_macro_leading_colons_and_shorthand() {
    let key: &str = "alpha";
    let value: Option<u32> = Some(77);
    let builder: EntryBuilder<'_> = proto_packet::message!(::proto_packet_test::messages::collections::EntryBuilder {
        key,
        value?,
    });
    let decoded: Entry = Entry::decode_from_slice(&builder.encode_to_vec().unwrap()).unwrap();
    assert_eq!(decoded.key(), Some("alpha"));
    assert_eq!(decoded.value(), Some(77));

    let value: Option<u32> = None;
    let builder: EntryBuilder<'_> = proto_packet::message!(EntryBuilder { key, value? });
    let decoded: Entry = Entry::decode_from_slice(&builder.encode_to_vec().unwrap()).unwrap();
    assert_eq!(decoded.key(), Some("alpha"));
    assert_eq!(decoded.value(), None);
}

#[test]
fn mapped_set_and_map_fused_pass_count() {
    static SET_CALLS: AtomicUsize = AtomicUsize::new(0);
    static MAP_CALLS: AtomicUsize = AtomicUsize::new(0);

    let input_set: BTreeSet<String> =
        BTreeSet::from(["alpha".to_string(), "beta".to_string(), "gamma".to_string()]);
    SET_CALLS.store(0, Ordering::SeqCst);
    let mapped_set: Set<'_, &str> = unsafe {
        Set::mapped(&input_set, |item: &String| {
            SET_CALLS.fetch_add(1, Ordering::SeqCst);
            item.as_str()
        })
    };
    let len: usize = mapped_set.source_len().unwrap();
    assert_eq!(
        SET_CALLS.load(Ordering::SeqCst),
        input_set.len(),
        "Set::mapped source_len should visit each element once"
    );
    let encoded: Vec<u8> = encode_to_vec(&mapped_set).unwrap();
    assert_eq!(encoded.len(), len);
    assert_eq!(decode::<BTreeSet<String>>(&encoded).unwrap(), input_set);

    let input_map: BTreeMap<String, String> = BTreeMap::from([
        ("a".to_string(), "one".to_string()),
        ("b".to_string(), "two".to_string()),
        ("c".to_string(), "three".to_string()),
    ]);
    MAP_CALLS.store(0, Ordering::SeqCst);
    let mapped_map: Map<'_, &str, &str> = unsafe {
        Map::mapped(&input_map, |k: &String, v: &String| {
            MAP_CALLS.fetch_add(1, Ordering::SeqCst);
            (k.as_str(), v.as_str())
        })
    };
    let len: usize = mapped_map.source_len().unwrap();
    assert_eq!(
        MAP_CALLS.load(Ordering::SeqCst),
        input_map.len(),
        "Map::mapped source_len should visit each entry once"
    );
    let encoded: Vec<u8> = encode_to_vec(&mapped_map).unwrap();
    assert_eq!(encoded.len(), len);
    assert_eq!(
        decode::<BTreeMap<String, String>>(&encoded).unwrap(),
        input_map
    );
}

#[test]
fn panic_safety_buf_setters_and_boxed_array() {
    static PANIC_AT_CALL: AtomicUsize = AtomicUsize::new(0);

    // Panicking during VariantBuf::set_list leaves VariantBuf valid and unchanged.
    let initial: BigIntCase = BigIntCase::Value(BigInt::from_text("42").unwrap());
    let mut variant_buf: BigIntCaseBuf = BigIntCaseBuf::try_from(&initial).unwrap();
    let before: Vec<u8> = variant_buf.as_bytes().to_vec();
    let items: [BigInt; 2] = [
        BigInt::from_text("1").unwrap(),
        BigInt::from_text("2").unwrap(),
    ];
    PANIC_AT_CALL.store(0, Ordering::SeqCst);
    let panicking_list: List<'_, &BigInt> = unsafe {
        List::mapped(&items, |item: &BigInt| {
            // Succeed during source_len (2 calls), panic during encode_source_unchecked (call 3).
            if PANIC_AT_CALL.fetch_add(1, Ordering::SeqCst) == 2 {
                panic!("simulated panic during variant encode");
            }
            item
        })
    };
    let caught = catch_unwind(AssertUnwindSafe(|| {
        let _ = variant_buf.set_list(&panicking_list);
    }));
    assert!(caught.is_err());
    assert_eq!(variant_buf.as_bytes(), before.as_slice());
    assert_eq!(
        BigIntCaseBuf::new(variant_buf.as_bytes().to_vec())
            .unwrap()
            .decode(),
        initial
    );

    // Panicking during StructBuf tail setter leaves StructBuf valid and unchanged.
    let list_fields: ListFields = ListFields::new(
        vec![1, 2],
        vec![true],
        vec!["a".to_string()],
        vec![Point::new(1, 2)],
        vec![],
        vec![vec![1, 2]],
        None,
        vec![],
    );
    let mut struct_buf: ListFieldsBuf = ListFieldsBuf::try_from(&list_fields).unwrap();
    let before: Vec<u8> = struct_buf.as_bytes().to_vec();
    let strings: [String; 2] = ["x".to_string(), "y".to_string()];
    PANIC_AT_CALL.store(0, Ordering::SeqCst);
    let panicking_strings: List<'_, &str> = unsafe {
        List::mapped(&strings, |item: &String| {
            if PANIC_AT_CALL.fetch_add(1, Ordering::SeqCst) == 2 {
                panic!("simulated panic during struct tail encode");
            }
            item.as_str()
        })
    };
    let caught = catch_unwind(AssertUnwindSafe(|| {
        let _ = struct_buf.set_three(&panicking_strings);
    }));
    assert!(caught.is_err());
    assert_eq!(struct_buf.as_bytes(), before.as_slice());
    assert_eq!(
        ListFieldsBuf::new(struct_buf.as_bytes().to_vec())
            .unwrap()
            .decode(),
        list_fields
    );

    // Panicking during MessageBuf setter with Map::mapped leaves MessageBuf valid and unchanged.
    let mut msg_buf: CollectionsBuf = CollectionsBuf::try_from(
        &Collections::default().with_seven(Some(BTreeMap::from([("ok".to_string(), 1)]))),
    )
    .unwrap();
    let before: Vec<u8> = msg_buf.as_bytes().to_vec();
    let entries: BTreeMap<String, u32> =
        BTreeMap::from([("a".to_string(), 1), ("b".to_string(), 2)]);
    PANIC_AT_CALL.store(0, Ordering::SeqCst);
    let panicking_map: Map<'_, &str, u32> = unsafe {
        Map::mapped(&entries, |k: &String, v: &u32| {
            // Succeed during source_len (2 calls), panic during encode (call 3).
            if PANIC_AT_CALL.fetch_add(1, Ordering::SeqCst) == 2 {
                panic!("simulated panic during map encode");
            }
            (k.as_str(), *v)
        })
    };
    let caught = catch_unwind(AssertUnwindSafe(|| {
        let _ = msg_buf.set_seven(&panicking_map);
    }));
    assert!(caught.is_err());
    assert_eq!(msg_buf.as_bytes(), before.as_slice());
    assert_eq!(
        CollectionsBuf::new(msg_buf.as_bytes().to_vec())
            .unwrap()
            .as_ref()
            .seven()
            .unwrap()
            .get("ok"),
        Some(1)
    );

    // Panicking Set::mapped leaves SetFieldsBuf valid and unchanged.
    let set_fields: SetFields = SetFields::new(
        BTreeSet::from([1]),
        BTreeSet::from(["keep".to_string()]),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        None,
        BTreeSet::new(),
        BTreeSet::new(),
    );
    let mut set_buf: SetFieldsBuf = SetFieldsBuf::try_from(&set_fields).unwrap();
    let before: Vec<u8> = set_buf.as_bytes().to_vec();
    let set_input: BTreeSet<String> = BTreeSet::from(["a".to_string(), "b".to_string()]);
    PANIC_AT_CALL.store(0, Ordering::SeqCst);
    let panicking_set: Set<'_, &str> = unsafe {
        Set::mapped(&set_input, |s: &String| {
            if PANIC_AT_CALL.fetch_add(1, Ordering::SeqCst) == 2 {
                panic!("simulated panic during set encode");
            }
            s.as_str()
        })
    };
    let caught = catch_unwind(AssertUnwindSafe(|| {
        let _ = set_buf.set_two(&panicking_set);
    }));
    assert!(caught.is_err());
    assert_eq!(set_buf.as_bytes(), before.as_slice());

    // Boxed array decode and drop with heap-allocating elements (Miri-checked).
    let raw: Vec<u8> =
        encode_to_vec(&["one".to_string(), "two".to_string(), "three".to_string()]).unwrap();
    let boxed: Box<[String; 3]> = ArrayRef::<String, 3>::new(&raw).unwrap().decode_boxed();
    assert_eq!(
        *boxed,
        ["one".to_string(), "two".to_string(), "three".to_string()]
    );
    drop(boxed);
}

#[test]
fn view_mut_as_view_and_collections_buf_coverage() {
    // Exercise ViewMut::as_view() on both Native and Encoded forms.
    let mut native: ArrayFields = ArrayFields::new(
        [1.0, 2.0, 3.0].map(proto_packet::types::Float32::new),
        [true, false],
        [Point::new(1, 2), Point::new(3, 4)],
        [[1, 2, 3], [4, 5, 6]],
        Some([10, 20, 30, 40]),
        vec![[1, 2]],
        ["a".to_string(), "b".to_string()],
        None,
    );
    let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&native).unwrap();
    let mut raw: Vec<u8> = buf.as_bytes().to_vec();

    let mut native_vm: ArrayFieldsViewMut<'_> = ArrayFieldsViewMut::from(&mut native);
    assert_eq!(native_vm.as_view(), ArrayFieldsView::from(&buf));
    native_vm.set_two([false, true]);
    native_vm.set_five_at(2, 99).unwrap();
    assert_eq!(native_vm.as_view().five().unwrap().get(2), Some(99));

    let mut buf_vm: ArrayFieldsViewMut<'_> = ArrayFieldsViewMut::from(&mut buf);
    buf_vm.set_two([false, true]);
    buf_vm.set_five_at(2, 99).unwrap();
    assert_eq!(buf_vm.as_view().five().unwrap().get(2), Some(99));
    assert_eq!(buf_vm.as_view(), ArrayFieldsView::from(&native));

    let mut encoded_vm: ArrayFieldsViewMut<'_> =
        ArrayFieldsViewMut::from(ArrayFieldsMut::new(&mut raw).unwrap());
    encoded_vm.set_two([false, true]);
    encoded_vm.set_five_at(2, 99).unwrap();
    assert_eq!(encoded_vm.as_view(), ArrayFieldsView::from(&native));

    // Exercise CollectionsBuf fields 5, 6, 8, 9, and 10.
    let e1: Entry = Entry::default()
        .with_key(Some("a".to_string()))
        .with_value(Some(1));
    let e2: Entry = Entry::default()
        .with_key(Some("b".to_string()))
        .with_value(Some(2));
    let e3: Entry = Entry::default()
        .with_key(Some("c".to_string()))
        .with_value(Some(3));
    let mut cbuf: CollectionsBuf = CollectionsBuf::try_from(&Collections::default()).unwrap();
    let bits: [bool; 10] = [
        true, false, true, false, true, false, true, false, true, true,
    ];
    cbuf.set_five(Some(&bits)).unwrap();
    cbuf.set_five_at(1, &true).unwrap();
    cbuf.set_six(Some(&["x".to_string(), "y".to_string()]))
        .unwrap();
    cbuf.set_six_at(1, "updated").unwrap();
    cbuf.set_eight(&BTreeMap::from([(e1.clone(), e2.clone())]))
        .unwrap();
    cbuf.set_eight_entry(&e2, &e3).unwrap();
    cbuf.set_nine(Some(&[e1.clone(), e2.clone()])).unwrap();
    cbuf.set_nine_at(0, &e3).unwrap();
    cbuf.set_ten(&BTreeSet::from([e1.clone()])).unwrap();
    assert_eq!(cbuf.add_ten_element(&e2), Ok(true));
    assert_eq!(cbuf.remove_ten_element(&e1), Ok(true));

    let decoded: Collections = CollectionsBuf::new(cbuf.as_bytes().to_vec())
        .unwrap()
        .decode();
    let mut expected_bits: [bool; 10] = bits;
    expected_bits[1] = true;
    assert_eq!(decoded.five(), Some(&expected_bits));
    assert_eq!(
        decoded.six(),
        Some(&["x".to_string(), "updated".to_string()])
    );
    assert_eq!(
        decoded.eight(),
        Some(&BTreeMap::from([
            (e1.clone(), e2.clone()),
            (e2.clone(), e3.clone())
        ]))
    );
    assert_eq!(decoded.nine(), Some(&[e3, e2.clone()]));
    assert_eq!(decoded.ten(), Some(&BTreeSet::from([e2])));

    // Exercise CollectionsBuilder.
    let six_arr: [&str; 2] = ["x", "updated"];
    let cbuilder: CollectionsBuilder<'_> = CollectionsBuilder {
        one: None,
        two: None,
        three: None,
        four: None,
        five: Some(&expected_bits),
        six: Some(&six_arr),
        seven: None,
        eight: Some(Map::default()),
        nine: None,
        ten: Some(Set::default()),
    };
    let built: Collections =
        Collections::decode_from_slice(&cbuilder.encode_to_vec().unwrap()).unwrap();
    assert_eq!(built.five(), Some(&expected_bits));
    assert_eq!(built.six(), Some(&["x".to_string(), "updated".to_string()]));

    // Exercise BitsetFieldsBuf and MapFieldsBuilder / SetFieldsBuilder.
    let bs_fields: BitsetFields = BitsetFields::new(
        [true, false].as_slice().into(),
        None,
        vec![[true].as_slice().into()],
        BTreeMap::from([([false].as_slice().into(), [true].as_slice().into())]),
    );
    let mut bs_buf: BitsetFieldsBuf = BitsetFieldsBuf::try_from(&bs_fields).unwrap();
    let bs_new: Bitset = [true, true, false].as_slice().into();
    bs_buf.set_one(&bs_new).unwrap();
    bs_buf.set_three_at(0, &bs_new.as_encoded()).unwrap();
    bs_buf
        .set_four_entry(&bs_new.as_encoded(), &bs_new.as_encoded())
        .unwrap();
    assert_eq!(bs_buf.decode().one(), &bs_new);
    assert_eq!(bs_buf.decode().three(), std::slice::from_ref(&bs_new));

    let map_builder_bytes: Vec<u8> = MapFieldsBuilder {
        one: Map::from(&[(1u32, 2u64)][..]),
        two: Map::from(&[("a", "b")][..]),
        three: Map::default(),
        four: Map::default(),
        five: Map::default(),
        six: None,
        seven: Map::default(),
    }
    .encode_to_vec()
    .unwrap();
    assert_eq!(
        MapFieldsBuf::new(map_builder_bytes)
            .unwrap()
            .as_ref()
            .two()
            .get("a"),
        Some("b")
    );

    let set_builder_bytes: Vec<u8> = SetFieldsBuilder {
        one: Set::from(&[1u32, 2][..]),
        two: Set::from(&["a", "b"][..]),
        three: Set::default(),
        four: Set::default(),
        five: Set::default(),
        six: None,
        seven: Set::default(),
        eight: Set::default(),
    }
    .encode_to_vec()
    .unwrap();
    assert!(
        SetFieldsBuf::new(set_builder_bytes)
            .unwrap()
            .as_ref()
            .two()
            .contains("b")
    );
}

#[test]
fn new_number_type_builders_and_setters() {
    // Float16 and Float128 builders and buf setters.
    let f16_a: Float16 = Float16::from_f32(1.5);
    let f16_b: Float16 = Float16::from_f32(-2.25);
    let f128_a: Float128 = Float128::from_text("3.14159265358979323846").unwrap();
    let f128_b: Float128 = Float128::from_text("-42.5").unwrap();
    let float_fields: FloatFields = FloatFields::new(
        f16_a,
        f128_a,
        Some(f16_b),
        Some(f128_b),
        vec![f16_a],
        [f128_a, f128_b],
        BTreeSet::from([f16_b, f16_a]),
        BTreeMap::from([(f128_b, f16_b), (f128_a, f16_a)]),
        vec![Halves::new(f16_a, f16_b)],
        vec![Quads::new(f128_a, f128_b)],
    );
    let built_floats: Vec<u8> = FloatFieldsBuilder {
        one: f16_a,
        two: f128_a,
        three: Some(f16_b),
        four: Some(f128_b),
        five: List::from(&[f16_a][..]),
        six: &[f128_a, f128_b],
        seven: Set::from(&[f16_b, f16_a][..]),
        eight: Map::from(&[(f128_b, f16_b), (f128_a, f16_a)][..]),
        nine: List::from(&[Halves::new(f16_a, f16_b)][..]),
        ten: List::from(&[Quads::new(f128_a, f128_b)][..]),
    }
    .encode_to_vec()
    .unwrap();
    assert_eq!(built_floats, float_fields.encode_to_vec().unwrap());

    let mut fbuf: FloatFieldsBuf = FloatFieldsBuf::try_from(&float_fields).unwrap();
    fbuf.set_one(f16_b);
    fbuf.set_two(f128_b);
    fbuf.set_six_at(0, f128_b).unwrap();
    fbuf.set_eight_entry(&f128_a, &f16_b).unwrap();
    assert_eq!(fbuf.decode().one(), f16_b);
    assert_eq!(fbuf.decode().two(), f128_b);

    let fmsg_bytes: Vec<u8> = FloatMessageBuilder {
        one: Some(f16_a),
        two: Some(f128_a),
        three: Some(List::from(&[f128_a, f128_b][..])),
    }
    .encode_to_vec()
    .unwrap();
    let mut fmsg_buf: FloatMessageBuf = FloatMessageBuf::new(fmsg_bytes).unwrap();
    fmsg_buf.set_one(Some(f16_b)).unwrap();
    fmsg_buf.set_two(Some(f128_b)).unwrap();
    assert_eq!(
        fmsg_buf.decode(),
        FloatMessage::default()
            .with_one(Some(f16_b))
            .with_two(Some(f128_b))
            .with_three(Some(vec![f128_a, f128_b]))
    );
    let mut fcase_buf: FloatCaseBuf = FloatCaseBuf::try_from(&FloatCase::Half(f16_a)).unwrap();
    fcase_buf.set_quad(f128_a).unwrap();
    assert_eq!(fcase_buf.decode(), FloatCase::Quad(f128_a));

    // Fixed64 and Fixed128 builders and buf setters.
    let fx1: Fixed64<18, 2> = Fixed64::from_text("12345.67").unwrap();
    let fx2: Fixed128<19, 2> = Fixed128::from_text("-9876543210123456.78").unwrap();
    let fx3: Fixed128<38, 38> = Fixed128::from_text("0.5").unwrap();
    let fx4: Fixed64<1, 0> = Fixed64::from_text("9").unwrap();
    let fx5: Fixed64<10, 2> = Fixed64::from_text("12.34").unwrap();
    let fx5_b: Fixed64<10, 2> = Fixed64::from_text("56.78").unwrap();
    let fx7: Fixed128<30, 10> = Fixed128::from_text("1.25").unwrap();
    let fx8: Fixed64<5, 0> = Fixed64::from_text("7").unwrap();
    let fx9v: Fixed128<20, 5> = Fixed128::from_text("99.12345").unwrap();
    let fixed_fields: FixedFields = FixedFields::new(
        fx1,
        fx2,
        fx3,
        fx4,
        Some(fx5),
        vec![fx5],
        [fx7, fx7],
        BTreeSet::from([fx8]),
        BTreeMap::from([(fx5, fx9v)]),
        vec![Prices::new(fx5, fx5_b)],
    );
    let built_fixed: Vec<u8> = FixedFieldsBuilder {
        one: fx1,
        two: fx2,
        three: fx3,
        four: fx4,
        five: Some(fx5),
        six: List::from(&[fx5][..]),
        seven: &[fx7, fx7],
        eight: Set::from(&[fx8][..]),
        nine: Map::from(&[(fx5, fx9v)][..]),
        ten: List::from(&[Prices::new(fx5, fx5_b)][..]),
    }
    .encode_to_vec()
    .unwrap();
    assert_eq!(built_fixed, fixed_fields.encode_to_vec().unwrap());

    let mut fxbuf: FixedFieldsBuf = FixedFieldsBuf::try_from(&fixed_fields).unwrap();
    fxbuf.set_five(Some(fx5_b));
    fxbuf.set_six_at(0, &fx5_b).unwrap();
    assert_eq!(fxbuf.decode().five(), Some(fx5_b));
    assert_eq!(fxbuf.decode().six(), &[fx5_b]);

    let fxmsg_bytes: Vec<u8> = FixedMessageBuilder {
        one: Some(fx5),
        two: Some(Fixed128::<38, 0>::from_text("123456789").unwrap()),
        three: Some(Map::from(&[(fx5, "usd")][..])),
    }
    .encode_to_vec()
    .unwrap();
    let mut fxmsg_buf: FixedMessageBuf = FixedMessageBuf::new(fxmsg_bytes).unwrap();
    fxmsg_buf.set_one(Some(fx5_b)).unwrap();
    assert_eq!(fxmsg_buf.decode().one(), Some(fx5_b));
    let mut fxcase_buf: FixedCaseBuf = FixedCaseBuf::try_from(&FixedCase::Small(fx5)).unwrap();
    let big_fx: Fixed128<38, 10> = Fixed128::from_text("100.5").unwrap();
    fxcase_buf.set_large(big_fx).unwrap();
    assert_eq!(fxcase_buf.decode(), FixedCase::Large(big_fx));

    // BigInt builders and buf setters.
    let b1: BigInt = BigInt::from_text("-1000").unwrap();
    let b2: BigInt = BigInt::from_text("2000").unwrap();
    let bi_fields: BigIntFields = BigIntFields::new(
        b1.clone(),
        Some(b2.clone()),
        vec![b1.clone()],
        [b1.clone(), b2.clone()],
        BTreeSet::from([b1.clone(), b2.clone()]),
        BTreeMap::from([(b1.clone(), b2.clone())]),
    );
    let bi_five: BTreeSet<BigInt> = BTreeSet::from([b1.clone(), b2.clone()]);
    let bi_six_entries: [(BigInt, &BigInt); 1] = [(b1.clone(), &b2)];
    let built_bi: Vec<u8> = BigIntFieldsBuilder {
        one: &b1,
        two: Some(&b2),
        three: List::from(&[&b1][..]),
        four: &[&b1, &b2],
        five: Set::from(&bi_five),
        six: Map::from(&bi_six_entries[..]),
    }
    .encode_to_vec()
    .unwrap();
    assert_eq!(built_bi, bi_fields.encode_to_vec().unwrap());

    let mut bi_buf: BigIntFieldsBuf = BigIntFieldsBuf::try_from(&bi_fields).unwrap();
    bi_buf.set_one(&b2).unwrap();
    bi_buf.set_three_at(0, &b2.as_encoded()).unwrap();
    assert_eq!(bi_buf.decode().one(), &b2);
    assert_eq!(bi_buf.decode().three(), std::slice::from_ref(&b2));

    let bi_msg_entries: [(BigInt, &str); 1] = [(b1.clone(), "neg")];
    let bi_msg_bytes: Vec<u8> = BigIntMessageBuilder {
        one: Some(&b1),
        two: Some(List::from(&[&b1, &b2][..])),
        three: Some(Map::from(&bi_msg_entries[..])),
    }
    .encode_to_vec()
    .unwrap();
    let mut bi_msg_buf: BigIntMessageBuf = BigIntMessageBuf::new(bi_msg_bytes).unwrap();
    bi_msg_buf.set_one(Some(&b2)).unwrap();
    assert_eq!(
        bi_msg_buf.decode(),
        BigIntMessage::default()
            .with_one(Some(b2.clone()))
            .with_two(Some(vec![b1.clone(), b2]))
            .with_three(Some(BTreeMap::from([(b1, "neg".to_string())])))
    );

    // Probability builders and buf setters.
    let p8: Probability8 = Probability8::from_f64(0.25);
    let p8_b: Probability8 = Probability8::from_f64(0.75);
    let p16: Probability16 = Probability16::from_f64(0.5);
    let p32: Probability32 = Probability32::from_f64(0.125);
    let prob_fields: ProbabilityFields = ProbabilityFields::new(
        p8,
        p16,
        p32,
        Some(p8_b),
        vec![p32],
        [p16, p16, p16],
        BTreeMap::from([(p8, p32)]),
        vec![Odds::new(p16, p16)],
    );
    let built_prob: Vec<u8> = ProbabilityFieldsBuilder {
        one: p8,
        two: p16,
        three: p32,
        four: Some(p8_b),
        five: List::from(&[p32][..]),
        six: &[p16, p16, p16],
        seven: Map::from(&[(p8, p32)][..]),
        eight: List::from(&[Odds::new(p16, p16)][..]),
    }
    .encode_to_vec()
    .unwrap();
    assert_eq!(built_prob, prob_fields.encode_to_vec().unwrap());

    let mut pbuf: ProbabilityFieldsBuf = ProbabilityFieldsBuf::try_from(&prob_fields).unwrap();
    pbuf.set_one(p8_b);
    pbuf.set_six_at(1, p16).unwrap();
    assert_eq!(pbuf.decode().one(), p8_b);

    let pmsg_bytes: Vec<u8> = ProbabilityMessageBuilder {
        one: Some(p8),
        two: Some(p32),
    }
    .encode_to_vec()
    .unwrap();
    let mut pmsg_buf: ProbabilityMessageBuf = ProbabilityMessageBuf::new(pmsg_bytes).unwrap();
    pmsg_buf.set_one(Some(p8_b)).unwrap();
    assert_eq!(
        pmsg_buf.decode(),
        ProbabilityMessage::default()
            .with_one(Some(p8_b))
            .with_two(Some(p32))
    );
    let mut pcase_buf: ProbabilityCaseBuf =
        ProbabilityCaseBuf::try_from(&ProbabilityCase::Eight(p8)).unwrap();
    pcase_buf.set_thirty_two(p32).unwrap();
    assert_eq!(pcase_buf.decode(), ProbabilityCase::ThirtyTwo(p32));
}

#[derive(Debug, Default)]
struct BatchGreeter;

impl Greeter for BatchGreeter {
    type Context = ();

    async fn greet(
        &self,
        _context: &(),
        request: GreetRequest,
    ) -> Result<GreetResponse, ServiceError> {
        let name: &str = request.name().ok_or(ServiceErrorReason::BadRequest)?;
        Ok(GreetResponse::default().with_greeting(Some(format!("Hi, {name}"))))
    }

    async fn step(&self, _context: &(), request: Point) -> Result<Point, ServiceError> {
        Ok(Point::new(request.x() + 1, request.y() + 1))
    }

    async fn color(
        &self,
        _context: &(),
        _request: u16,
    ) -> Result<Option<proto_packet_test::enums::colors::Color>, ServiceError> {
        Ok(None)
    }

    async fn sum(&self, _context: &(), request: Vec<u32>) -> Result<u64, ServiceError> {
        Ok(request.into_iter().map(u64::from).sum())
    }
}

#[derive(Debug, Default)]
struct BatchNames;

impl Names for BatchNames {
    type Context = u32;

    async fn r#type(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }

    async fn self_(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }

    async fn handle(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }

    async fn new_(&self, context: &u32, request: u32) -> Result<u32, ServiceError> {
        Ok(request + context)
    }
}

#[derive(Debug, Default)]
struct StaticAuth(u32);

impl Authorize for StaticAuth {
    type Context = u32;

    async fn authorize(
        &self,
        _service: &str,
        _call: &str,
        _parts: &Parts,
    ) -> Result<Self::Context, ServiceError> {
        Ok(self.0)
    }
}

#[test]
fn blanket_service_transport_and_client_getters() {
    // Blanket Service impls for &S, Box<S>, and Arc<S>.
    let wrapper: GreeterService<BatchGreeter> = GreeterService::new(BatchGreeter);
    let borrowed_transport = LocalTransport::new(&wrapper, ());
    let client_ref: GreeterClient<_> = GreeterClient::new(&borrowed_transport);
    assert_eq!(client_ref.transport().format(), Format::Binary);
    assert_eq!(run(client_ref.sum(&[1, 2, 3])).unwrap(), 6);
    let _inner_ref = client_ref.into_transport();

    let boxed_transport = Box::new(LocalTransport::new(
        Box::new(GreeterService::new(BatchGreeter)),
        (),
    ));
    let client_box: GreeterClient<_> = GreeterClient::new(boxed_transport);
    let req: GreetRequest = GreetRequest::default().with_name(Some("Ada".to_string()));
    assert_eq!(
        run(client_box.greet(&req)).unwrap().greeting(),
        Some("Hi, Ada")
    );
    // Borrowing the request lets the caller reuse it immediately.
    assert_eq!(
        run(client_box.greet(&req)).unwrap().greeting(),
        Some("Hi, Ada")
    );

    let arc_transport = Arc::new(LocalTransport::new(
        Arc::new(GreeterService::new(BatchGreeter)),
        (),
    ));
    let client_arc: GreeterClient<_> = GreeterClient::new(arc_transport);
    assert_eq!(
        run(client_arc.step(&Point::new(3, 4))).unwrap(),
        Point::new(4, 5)
    );
    let _arc_back = client_arc.into_transport();

    // Service::into_service recovers the inner service implementation.
    let _inner: BatchGreeter = wrapper.into_service();

    // Blanket Authorize impls for &A, Box<A>, and Arc<A>.
    fn run_auth<A: Authorize<Context = u32>>(auth: A, parts: &Parts) -> Result<u32, ServiceError> {
        run(auth.authorize("services.Names", "type", parts))
    }
    let auth: StaticAuth = StaticAuth(5);
    let req: Request<Body> = Request::post("/services.Names/type")
        .body(Body::empty())
        .unwrap();
    let (parts, _): (Parts, Body) = req.into_parts();
    assert_eq!(run_auth(&auth, &parts), Ok(5));
    assert_eq!(run_auth(Box::new(StaticAuth(6)), &parts), Ok(6));
    assert_eq!(run_auth(Arc::new(StaticAuth(7)), &parts), Ok(7));

    let names_client: NamesClient<_> =
        NamesClient::new(LocalTransport::new(NamesService::new(BatchNames), 10));
    assert_eq!(run(names_client.r#type(4)).unwrap(), 14);
}

#[tokio::test]
async fn axum_status_404_405_and_413() {
    let app: Router = router(Arc::new(GreeterService::new(BatchGreeter)))
        .merge(authorized_router(
            Arc::new(NamesService::new(BatchNames)),
            Arc::new(StaticAuth(1)),
        ))
        .layer(DefaultBodyLimit::max(8));

    // 404 Not Found on an unknown service or path.
    let not_found = app
        .clone()
        .oneshot(
            Request::post("/services.Unknown/call")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(not_found.status(), StatusCode::NOT_FOUND);

    // 405 Method Not Allowed when calling a POST route with GET.
    let method_not_allowed = app
        .clone()
        .oneshot(
            Request::get("/services.Greeter/step")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(method_not_allowed.status(), StatusCode::METHOD_NOT_ALLOWED);

    // 413 Payload Too Large when request exceeds DefaultBodyLimit.
    let too_large = app
        .clone()
        .oneshot(
            Request::post("/services.Greeter/sum")
                .body(Body::from(vec![0u8; 64]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(too_large.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Authorized route still works with StaticAuth.
    let ok = app
        .oneshot(
            Request::post("/services.Names/type")
                .body(Body::from(5u32.to_le_bytes().to_vec()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let body = to_bytes(ok.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body.as_ref(), &6u32.to_le_bytes());
}

#[tokio::test]
#[cfg_attr(miri, ignore)]
async fn http_transport_failure_cases() {
    // Malformed base URL returns ClientError::Transport.
    let bad_url: HttpTransport = HttpTransport::new("not a valid url");
    let found: Result<Vec<u8>, ClientError> =
        bad_url.call("services.Greeter", "step", Vec::new()).await;
    assert!(matches!(found, Err(ClientError::Transport(_))), "{found:?}");

    // Connection refused on an unbound localhost port returns ClientError::Transport.
    let listener: std::net::TcpListener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let refused: HttpTransport = HttpTransport::new(format!("http://{addr}"));
    let found: Result<Vec<u8>, ClientError> =
        refused.call("services.Greeter", "step", Vec::new()).await;
    assert!(matches!(found, Err(ClientError::Transport(_))), "{found:?}");
}
