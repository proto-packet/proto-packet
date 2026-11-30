#[macro_use]
mod support;

use proto_packet::DecodeError;
use proto_packet::io::EncodedList;
use proto_packet::io::{ArrayView, EncodedArray};
use proto_packet::types::Float32;
use proto_packet_test::structs::arrays::{
    ArrayFields, ArrayFieldsBuf, ArrayFieldsMut, ArrayFieldsRef, ArrayFieldsView,
    ArrayFieldsViewMut,
};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::nested::Point;
use support::{join, le32};

/// Creates a `String` from the `text`.
fn s(text: &str) -> String {
    text.to_string()
}

/// Creates an array of floats from the `values`.
fn floats(values: [f32; 3]) -> [Float32; 3] {
    values.map(Float32::new)
}

/// The `ArrayFields` with every optional array present.
fn present() -> ArrayFields {
    ArrayFields::new(
        floats([1.0, 2.0, 3.0]),
        [true, false],
        [Point::new(1, 2), Point::new(3, 4)],
        [[1, 2, 3], [4, 5, 6]],
        Some([7, 8, 9, 10]),
        vec![[1, 2]],
        [s("a"), s("bc")],
        Some([vec![1], vec![]]),
    )
}

/// The `ArrayFields` with every optional array absent.
fn absent() -> ArrayFields {
    present()
        .with_five(None)
        .with_six(Vec::default())
        .with_eight(None)
}

#[test]
fn forms() {
    let values: Vec<ArrayFields> = vec![
        present(),
        absent(),
        absent()
            .with_one(floats([f32::NAN, 0.0, f32::INFINITY]))
            .with_two([true, true])
            .with_seven([s(""), s("")]),
        present()
            .with_five(Some([0; 4]))
            .with_six(vec![[0, 0], [u32::MAX, 1], [2, 3]])
            .with_eight(Some([vec![], vec![]])),
        present().with_eight(Some([vec![1, 2, 3], vec![4]])),
    ];
    for value in values {
        check_forms!(
            &value,
            ArrayFields,
            ArrayFieldsRef,
            ArrayFieldsBuf,
            ArrayFieldsView
        );
    }
}

#[test]
fn bytes() {
    // [one][two][three][four][five][bits: five, eight][ends: 2][six][seven][eight]
    // the end list is at 44 & ends the header at 52, & the ends count from it
    let expected: Vec<u8> = join(&[
        // one: three floats, back to back
        &[0, 0, 0x80, 0x3F],
        &[0, 0, 0, 0x40],
        &[0, 0, 0x40, 0x40],
        // two: a `bool` is a bit in an array
        &[0b01],
        // three: two structs, back to back
        &[1, 0, 0, 0, 2, 0, 0, 0],
        &[3, 0, 0, 0, 4, 0, 0, 0],
        // four: an array of arrays is its inner arrays back to back
        &[1, 2, 3, 4, 5, 6],
        // five
        &[7, 0, 8, 0, 9, 0, 10, 0],
        &[0b11],
        // the ends of six & seven
        &le32(16),
        &le32(23),
        // six: a list of arrays, each exactly its size
        &[1, 0, 0, 0, 2, 0, 0, 0],
        // seven: the end of the first string & then both, with no count
        &le32(5),
        b"a",
        b"bc",
        // eight: the end of the first list & then both
        &le32(5),
        &[1],
    ]);
    assert_eq!(encode!(&present()), expected);

    // an absent array in the header is zeros, & one in the tail is empty
    let expected: Vec<u8> = join(&[
        &[0, 0, 0x80, 0x3F],
        &[0, 0, 0, 0x40],
        &[0, 0, 0x40, 0x40],
        &[0b01],
        &[1, 0, 0, 0, 2, 0, 0, 0],
        &[3, 0, 0, 0, 4, 0, 0, 0],
        &[1, 2, 3, 4, 5, 6],
        &[0; 8],
        &[0b00],
        &le32(8),
        &le32(15),
        &le32(5),
        b"a",
        b"bc",
    ]);
    assert_eq!(encode!(&absent()), expected);
}

#[test]
fn fixed_size_elements() {
    let test_cases: &[(&[u8], Option<[u16; 2]>)] = &[
        (&[1, 0, 2, 0], Some([1, 2])),
        (&[0xFF, 0xFF, 0, 0], Some([u16::MAX, 0])),
        (&[], None),
        (&[1, 0, 2], None),
        (&[1, 0, 2, 0, 3], None),
    ];
    for (bytes, expected) in test_cases {
        let decoded: Option<[u16; 2]> = EncodedArray::<u16, 2>::new(bytes)
            .ok()
            .map(|array: EncodedArray<'_, u16, 2>| array.decode());
        assert_eq!(decoded, *expected, "bytes: {bytes:?}");
    }

    // an array of arrays, & an array in a list
    let nested: EncodedArray<'_, [u8; 3], 2> = EncodedArray::new(&[1, 2, 3, 4, 5, 6]).unwrap();
    assert_eq!(nested.decode(), [[1, 2, 3], [4, 5, 6]]);
    let list: EncodedList<'_, [u8; 3]> = EncodedList::new(&[1, 2, 3, 4, 5, 6]).unwrap();
    assert_eq!(list.decode(), [[1, 2, 3], [4, 5, 6]]);
    assert!(EncodedList::<[u8; 3]>::new(&[1, 2, 3, 4]).is_err());
}

#[test]
fn bool_elements() {
    const T: bool = true;
    const F: bool = false;

    let test_cases: &[(&[u8], Option<[bool; 10]>)] = &[
        (&[0, 0], Some([F; 10])),
        (&[0xFF, 0b11], Some([T; 10])),
        (
            &[0b0000_0101, 0b0000_0010],
            Some([T, F, T, F, F, F, F, F, F, T]),
        ),
        // a bit after the last element
        (&[0, 0b100], None),
        (&[0, 0x80], None),
        // not its size
        (&[0], None),
        (&[0, 0, 0], None),
    ];
    for (bytes, expected) in test_cases {
        let decoded: Option<[bool; 10]> = EncodedArray::<bool, 10>::new(bytes)
            .ok()
            .map(|array: EncodedArray<'_, bool, 10>| array.decode());
        assert_eq!(decoded, *expected, "bytes: {bytes:?}");
    }

    // a whole number of bytes has no bits after the last element
    assert_eq!(
        EncodedArray::<bool, 8>::new(&[0xFF]).unwrap().decode(),
        [T; 8]
    );
    assert_eq!(
        EncodedArray::<bool, 1>::new(&[0b10]).unwrap_err(),
        DecodeError::InvalidBitPadding
    );
    // an array of arrays of `bool` is whole bytes for each inner array
    let nested: EncodedArray<'_, [bool; 3], 2> = EncodedArray::new(&[0b011, 0b100]).unwrap();
    assert_eq!(nested.decode(), [[T, T, F], [F, F, T]]);
    assert!(EncodedArray::<[bool; 3], 2>::new(&[0b011, 0b1000]).is_err());
}

#[test]
fn variable_size_elements() {
    let test_cases: &[(&[u8], Option<[&str; 3]>)] = &[
        (
            &[10, 0, 0, 0, 10, 0, 0, 0, b'h', b'i', b'y', b'o'],
            Some(["hi", "", "yo"]),
        ),
        (&[8, 0, 0, 0, 8, 0, 0, 0], Some(["", "", ""])),
        (&[8, 0, 0, 0, 9, 0, 0, 0, b'a', b'b'], Some(["", "a", "b"])),
        // shorter than the ends
        (&[], None),
        (&[8, 0, 0, 0, 8, 0, 0], None),
        // an end before the elements
        (&[7, 0, 0, 0, 8, 0, 0, 0], None),
        // the ends go down
        (&[9, 0, 0, 0, 8, 0, 0, 0, b'a'], None),
        // an end past the end of the array
        (&[8, 0, 0, 0, 10, 0, 0, 0, b'a'], None),
        // an invalid element
        (&[8, 0, 0, 0, 8, 0, 0, 0, 0xFF], None),
    ];
    for (bytes, expected) in test_cases {
        let decoded: Option<[String; 3]> = EncodedArray::<String, 3>::new(bytes)
            .ok()
            .map(|array: EncodedArray<'_, String, 3>| array.decode());
        let expected: Option<[String; 3]> = expected.map(|expected: [&str; 3]| expected.map(s));
        assert_eq!(decoded, expected, "bytes: {bytes:?}");
    }

    // an array of one element has no ends, so it is just its element
    let one: EncodedArray<'_, String, 1> = EncodedArray::new(b"only").unwrap();
    assert_eq!(one.decode(), [s("only")]);
    assert_eq!(
        EncodedArray::<String, 1>::new(&[]).unwrap().decode(),
        [s("")]
    );
}

#[test]
fn elements_of_no_size() {
    let array: EncodedArray<'_, Empty, 2> = EncodedArray::new(&[]).unwrap();
    assert_eq!(array.len(), 2);
    assert_eq!(array.decode(), [Empty::new(); 2]);
    assert!(EncodedArray::<Empty, 2>::new(&[0]).is_err());
}

#[test]
fn getters() {
    let value: ArrayFields = present();
    let bytes: Vec<u8> = encode!(&value);
    let encoded: ArrayFieldsRef<'_> = ArrayFieldsRef::new(bytes.as_slice()).unwrap();

    assert_eq!(encoded.one().len(), 3);
    assert_eq!(encoded.one().get(2), Some(Float32::new(3.0)));
    assert_eq!(encoded.one().get(3), None);
    assert_eq!(encoded.two().decode(), [true, false]);
    assert_eq!(encoded.three().get(1).unwrap().x(), 3);
    assert_eq!(encoded.four().get(1).unwrap().decode(), [4, 5, 6]);
    assert_eq!(encoded.five().unwrap().iter().sum::<u16>(), 34);
    assert_eq!(encoded.six().get(0).unwrap().decode(), [1, 2]);
    assert_eq!(encoded.seven().iter().collect::<Vec<&str>>(), ["a", "bc"]);
    assert_eq!(encoded.eight().unwrap().get(0).unwrap().as_bytes(), [1]);

    let views: [ArrayFieldsView<'_>; 2] = [
        ArrayFieldsView::from(&value),
        ArrayFieldsView::from(encoded),
    ];
    for view in views {
        assert_eq!(view.one().len(), 3);
        assert_eq!(view.two().get(0), Some(true));
        assert_eq!(view.three().get(0).unwrap().y(), 2);
        assert_eq!(view.seven().get(1), Some("bc"));
        assert!(view.five().is_some());
    }
    assert_eq!(ArrayView::from(value.one()), ArrayView::from(encoded.one()));
}

#[test]
fn setters() {
    let expected: ArrayFields = present()
        .with_one(floats([4.0, 5.0, 6.0]))
        .with_two([false, true])
        .with_three([Point::new(9, 9), Point::new(8, 8)])
        .with_four([[6, 5, 4], [3, 2, 1]])
        .with_five(None);

    // an array in the header is set in place
    let mut bytes: Vec<u8> = encode!(&present());
    let mut encoded: ArrayFieldsMut<'_> = ArrayFieldsMut::new(bytes.as_mut_slice()).unwrap();
    encoded.set_one(expected.one());
    encoded.set_two(expected.two());
    encoded.set_three(expected.three());
    encoded.set_four(expected.four());
    encoded.set_five(expected.five());
    assert_eq!(bytes, encode!(&expected));

    let mut native: ArrayFields = present();
    let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&present()).unwrap();
    let views: [ArrayFieldsViewMut<'_>; 2] = [
        ArrayFieldsViewMut::from(&mut native),
        ArrayFieldsViewMut::from(&mut buf),
    ];
    for mut view in views {
        view.set_one(*expected.one());
        view.set_two(*expected.two());
        view.set_three(*expected.three());
        view.set_four(*expected.four());
        view.set_five(None);
    }
    assert_eq!(native, expected);
    assert_eq!(buf.decode(), expected);

    // an array in the tail is set by a buf
    type TestCase = ([String; 2], Option<[Vec<u8>; 2]>);
    let test_cases: Vec<TestCase> = vec![
        ([s(""), s("")], None),
        ([s("longer"), s("")], Some([vec![], vec![]])),
        ([s(""), s("strings")], Some([vec![1, 2, 3], vec![4, 5]])),
    ];
    for (seven, eight) in test_cases {
        let mut buf: ArrayFieldsBuf = ArrayFieldsBuf::try_from(&present()).unwrap();
        buf.set_six(&[[5, 6], [7, 8]]).unwrap();
        buf.set_seven(&seven).unwrap();
        buf.set_eight(eight.as_ref()).unwrap();
        let expected: ArrayFields = present()
            .with_six(vec![[5, 6], [7, 8]])
            .with_seven(seven)
            .with_eight(eight);
        assert_eq!(buf.as_bytes(), encode!(&expected), "{expected:?}");
    }
}
