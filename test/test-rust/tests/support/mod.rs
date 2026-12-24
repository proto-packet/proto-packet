//! The checks the tests of the generated code share.
//!
//! # Note
//! - The checks are macros, since the generated types have their encoding functions of their
//!   own, with no trait in common.

#![allow(dead_code, unused_macros)]

/// Checks that every form of a struct, a message or a variant agrees on the `value`. Gets the
/// encoded bytes.
///
/// # Note
/// - The forms are the native type, the ref, the buf and the view of each of them.
/// - Every form encodes to the same bytes, and every one of them writes every byte of it.
/// - The encoding of the `value` is also checked to be its only one.
/// - The `value` and its bytes are a test vector, of the type with the schema name of the
///   `native` type, or the `schema_name` of a type renamed in Rust. (see [record_vector])
macro_rules! check_forms {
    ($value:expr, $native:ident, $ref:ident, $buf:ident, $view:ident) => {
        check_forms!(
            $value,
            $native,
            $ref,
            $buf,
            $view,
            crate::support::schema_name::<$native>().as_str()
        )
    };
    ($value:expr, $native:ident, $ref:ident, $buf:ident, $view:ident, $schema_name:expr) => {{
        let value: &$native = $value;
        let bytes: Vec<u8> = encode!(value);
        assert_eq!(
            &$native::decode_from_slice(&bytes).unwrap(),
            value,
            "{value:?}"
        );
        assert_eq!(
            &unsafe { $native::decode_unchecked(&bytes) },
            value,
            "{value:?}"
        );

        let encoded: $ref<'_> = $ref::new(&bytes).unwrap();
        assert_eq!(encoded.as_bytes(), bytes.as_slice(), "{value:?}");
        assert_eq!(*value, encoded, "{value:?}");
        assert_eq!(&encoded.decode(), value, "{value:?}");
        assert_eq!(encode!(&encoded), bytes, "{value:?}");

        #[allow(clippy::unnecessary_fallible_conversions)]
        let buf: $buf = $buf::try_from(value).unwrap();
        assert_eq!(buf.as_bytes(), bytes.as_slice(), "{value:?}");
        assert_eq!(*value, buf, "{value:?}");
        assert_eq!(&buf.decode(), value, "{value:?}");
        assert_eq!($buf::decode_from_slice(&bytes).unwrap(), buf, "{value:?}");
        assert_eq!(encoded.to_buf(), buf, "{value:?}");
        assert_eq!(encode!(&buf), bytes, "{value:?}");

        assert_eq!($view::from(value), $view::from(encoded), "{value:?}");
        assert_eq!($view::from(value), $view::from(&buf), "{value:?}");
        for view in [$view::from(value), $view::from(encoded), $view::from(&buf)] {
            assert_eq!(encode!(&view), bytes, "{value:?}");
            check_every_byte_written!(&view, &bytes);
        }

        check_every_byte_written!(value, &bytes);
        check_every_byte_written!(&encoded, &bytes);
        check_every_byte_written!(&buf, &bytes);
        check_one_encoding!($native, &bytes);
        crate::support::record_vector($schema_name, value, &bytes);
        bytes
    }};
}

/// Encodes the `value` to a new vec, checking that its encoded length is its length.
///
/// # Note
/// - The `value` is evaluated once, so it can be an expression that moves a value.
macro_rules! encode {
    ($value:expr) => {{
        let value = $value;
        let bytes: Vec<u8> = value.encode_to_vec().unwrap();
        assert_eq!(bytes.len(), value.encoded_len().unwrap());
        bytes
    }};
}

/// Checks that the `value` encodes to the `bytes` whatever the target holds first, and never
/// past them.
///
/// # Note
/// - A byte an encoder doesn't write keeps what the target held, so targets of zeros, of ones and
///   of a pattern would differ.
/// - A target that is a byte too short is an error, and nothing is written to it.
macro_rules! check_every_byte_written {
    ($value:expr, $bytes:expr) => {{
        let bytes: &[u8] = $bytes;
        for fill in [0x00, 0xFF, 0xAA] {
            let mut target: Vec<u8> = vec![fill; bytes.len() + 3];
            let len: usize = $value.encode_to_slice(target.as_mut_slice()).unwrap();
            assert_eq!(len, bytes.len(), "fill: {fill:#04X}");
            assert_eq!(&target[..len], bytes, "fill: {fill:#04X}");
            assert_eq!(&target[len..], &[fill; 3], "fill: {fill:#04X}");

            let short: usize = bytes.len().saturating_sub(1);
            let mut target: Vec<u8> = vec![fill; short];
            let too_short: proto_packet::Error = proto_packet::Error::TooShort {
                expected: bytes.len(),
                actual: short,
            };
            if !bytes.is_empty() {
                assert_eq!(
                    $value.encode_to_slice(target.as_mut_slice()),
                    Err(too_short),
                    "fill: {fill:#04X}"
                );
                assert_eq!(target, vec![fill; short], "fill: {fill:#04X}");
            }
        }
    }};
}

/// Checks that the `builder` is encoded to the bytes of the native `value`.
macro_rules! check_builder {
    ($builder:expr, $value:expr $(,)?) => {
        // a match keeps the temporaries of the builder for the whole check
        match ($builder, $value) {
            (builder, value) => {
                let bytes: Vec<u8> = encode!(value);
                assert_eq!(encode!(builder), bytes, "{value:?}");
                assert_eq!(builder.encoded_len().unwrap(), bytes.len(), "{value:?}");
                check_every_byte_written!(builder, &bytes);
            }
        }
    };
}

/// Checks that every change to the `bytes` of a value of the `native` type is rejected, or is
/// the one encoding of another value.
///
/// # Note
/// - A change is a flipped bit, a shorter encoding, or a longer one.
/// - Under Miri, large encodings sample a bounded stride so the full suite runs in CI.
macro_rules! check_one_encoding {
    ($native:ident, $bytes:expr) => {{
        let bytes: &[u8] = $bytes;
        let mut changes: Vec<Vec<u8>> = Vec::default();
        if cfg!(miri) && bytes.len() > 24 {
            let step: usize = (bytes.len() / 16).max(1);
            for offset in (0..bytes.len()).step_by(step) {
                let mut changed: Vec<u8> = bytes.to_vec();
                changed[offset] ^= 1 << (offset % 8);
                changes.push(changed);
                changes.push(bytes[..offset].to_vec());
            }
        } else {
            for offset in 0..bytes.len() {
                for bit in 0..8 {
                    let mut changed: Vec<u8> = bytes.to_vec();
                    changed[offset] ^= 1 << bit;
                    changes.push(changed);
                }
                changes.push(bytes[..offset].to_vec());
            }
        }
        changes.push([bytes, &[0]].concat());
        for changed in changes {
            if let Ok(decoded) = $native::decode_from_slice(&changed) {
                assert_eq!(encode!(&decoded), changed, "{decoded:?}");
            }
        }
    }};
}

/// Creates a `String` from the `text`.
pub fn s(text: &str) -> String {
    text.to_string()
}

/// Creates a `Vector` with the coordinates.
pub fn vector(x: f32, y: f32, z: f32) -> proto_packet_test::structs::plain::Vector {
    use proto_packet::types::Float32;

    proto_packet_test::structs::plain::Vector::new(
        Float32::new(x),
        Float32::new(y),
        Float32::new(z),
    )
}

/// Creates a `Label` with the `text`.
pub fn label(text: &str) -> proto_packet_test::messages::nested::Label {
    proto_packet_test::messages::nested::Label::default().with_text(Some(s(text)))
}

/// Creates an `Entry` with the `key` and the `value`.
pub fn entry(key: &str, value: u32) -> proto_packet_test::messages::collections::Entry {
    proto_packet_test::messages::collections::Entry::default()
        .with_key(Some(s(key)))
        .with_value(Some(value))
}

/// Creates the `Color` with the `tag_number`.
pub fn color(tag_number: u16) -> proto_packet_test::enums::colors::Color {
    let tag_number: std::num::NonZeroU16 = std::num::NonZeroU16::new(tag_number).unwrap();
    proto_packet_test::enums::colors::Color::from_tag_number(tag_number)
}

/// Creates the builder of the `tree`, with its children mapped by this function.
pub fn tree_builder(
    tree: &proto_packet_test::structs::lists::Tree,
) -> proto_packet_test::structs::lists::TreeBuilder<'_> {
    proto_packet_test::structs::lists::TreeBuilder {
        value: tree.value(),
        children: unsafe { proto_packet::build::List::mapped(tree.children(), tree_builder) },
    }
}

/// Runs the `future` to its end.
///
/// # Panics
/// Panics if the future waits, which the futures of the tests never do.
pub fn run<F>(future: F) -> F::Output
where
    F: Future,
{
    let mut future = std::pin::pin!(future);
    let mut context: std::task::Context<'_> =
        std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the future waits"),
    }
}

/// Joins the `parts` of an encoding.
pub fn join(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// Gets the little-endian bytes of the `value`.
pub const fn le16(value: u16) -> [u8; 2] {
    value.to_le_bytes()
}

/// Gets the little-endian bytes of the `value`.
pub const fn le32(value: u32) -> [u8; 4] {
    value.to_le_bytes()
}

/// Gets the little-endian bytes of the `value`.
pub const fn le64(value: u64) -> [u8; 8] {
    value.to_le_bytes()
}

/// Gets the bits of a message with the fields of the `tags`, which are from 1 to 64.
pub fn bits(tags: &[u16]) -> [u8; 8] {
    le64(
        tags.iter()
            .fold(0, |bits: u64, tag: &u16| bits | 1 << (tag - 1)),
    )
}

/// Gets the bytes of a message with the `fields`, which are tag numbers in order with their values.
pub fn message(fields: &[(u16, &[u8])]) -> Vec<u8> {
    let Some((_, first)) = fields.split_last() else {
        return Vec::default();
    };
    let (low, high): (Vec<u16>, Vec<u16>) = fields
        .iter()
        .map(|(tag, _): &(u16, &[u8])| *tag)
        .partition(|tag: &u16| *tag <= 64);

    let mut bytes: Vec<u8> = join(&[&le16(high.len() as u16), &bits(low.as_slice())]);
    bytes.extend(high.into_iter().flat_map(le16));
    let mut end: u32 = 4 * first.len() as u32;
    for (_, value) in first {
        end += value.len() as u32;
        bytes.extend(le32(end));
    }
    bytes.extend(fields.iter().flat_map(|(_, value): &(u16, &[u8])| *value));
    bytes
}

/// The bytes of the `uuid` used by the tests, in the order of its string form.
pub const UUID_BYTES: [u8; 16] = [
    0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF,
];

/// Gets the `uuid` used by the tests, with the string form `00112233-4455-6677-8899-aabbccddeeff`.
pub const fn uuid() -> proto_packet::types::Uuid {
    proto_packet::types::Uuid::from_bytes(UUID_BYTES)
}

/// Checks that the `value` reads back the same from each format of serde the tests use: JSON and
/// YAML as text formats, and CBOR and postcard as binary ones. Gets its JSON.
///
/// # Note
/// - Postcard isn't self-describing, so it reads a struct as its fields in order.
pub fn check_serde<T>(value: &T) -> String
where
    T: proto_packet::serde::Serialize
        + proto_packet::serde::de::DeserializeOwned
        + PartialEq
        + std::fmt::Debug,
{
    let json: String = serde_json::to_string(value).unwrap();
    assert_eq!(&serde_json::from_str::<T>(&json).unwrap(), value, "{json}");

    let yaml: String = serde_norway::to_string(value).unwrap();
    assert_eq!(
        &serde_norway::from_str::<T>(&yaml).unwrap(),
        value,
        "{yaml}"
    );

    let mut cbor: Vec<u8> = Vec::default();
    ciborium::into_writer(value, &mut cbor).unwrap();
    assert_eq!(
        &ciborium::from_reader::<T, _>(cbor.as_slice()).unwrap(),
        value,
        "{value:?}"
    );

    let postcard: Vec<u8> = postcard::to_stdvec(value).unwrap();
    assert_eq!(
        &postcard::from_bytes::<T>(&postcard).unwrap(),
        value,
        "{value:?}"
    );
    json
}

/// Gets the JSON of the `value`.
pub fn json<T>(value: &T) -> String
where
    T: proto_packet::serde::Serialize,
{
    serde_json::to_string(value).unwrap()
}

/// Gets the YAML of the `value`.
pub fn yaml<T>(value: &T) -> String
where
    T: proto_packet::serde::Serialize,
{
    serde_norway::to_string(value).unwrap()
}

/// Reads a value from the `json`.
pub fn from_json<T>(json: &str) -> Result<T, serde_json::Error>
where
    T: proto_packet::serde::de::DeserializeOwned,
{
    serde_json::from_str(json)
}

/// Records the `value` of the type with the `schema_name` and its `bytes` as a test vector, which
/// the tests of every language check against, after checking that the JSON of the `value` reads
/// back to it.
///
/// # Note
/// - A vector is a line of JSON with the schema name of the type, the JSON of the value and the hex
///   of its bytes. (ex: `{"type":"a.Point","json":"{\"x\":1}","hex":"01"}`)
/// - Nothing is recorded unless `PACKET_VECTORS` names the file to add the vectors to.
pub fn record_vector<T>(schema_name: &str, value: &T, bytes: &[u8])
where
    T: proto_packet::serde::Serialize
        + proto_packet::serde::de::DeserializeOwned
        + PartialEq
        + std::fmt::Debug,
{
    static FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    if cfg!(miri) {
        return;
    }
    let json: String = serde_json::to_string(value).unwrap();
    assert_eq!(&serde_json::from_str::<T>(&json).unwrap(), value, "{json}");
    let Some(path) = std::env::var_os("PACKET_VECTORS") else {
        return;
    };
    let hex: String = bytes
        .iter()
        .map(|byte: &u8| format!("{byte:02x}"))
        .collect();
    let line: String = format!(
        "{{\"type\":{},\"json\":{},\"hex\":{}}}\n",
        serde_json::to_string(schema_name).unwrap(),
        serde_json::to_string(&json).unwrap(),
        serde_json::to_string(&hex).unwrap(),
    );
    let _guard: std::sync::MutexGuard<'_, ()> = FILE.lock().unwrap();
    let mut file: std::fs::File = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    std::io::Write::write_all(&mut file, line.as_bytes()).unwrap();
}

/// Gets the name of the generated struct, message or variant `T` in the schema, with its mod path.
/// (ex: `structs.fields.GeneralFields`)
///
/// # Note
/// - The generated type is in a folder and a file of its own, which aren't in its mod path.
/// - A type renamed in Rust has its Rust name.
pub fn schema_name<T>() -> String {
    let path: &str = std::any::type_name::<T>();
    let mut names: Vec<&str> = path
        .split("::")
        .skip(1)
        .map(|name: &str| name.trim_start_matches("r#"))
        .collect();
    let type_name: &str = names.pop().unwrap();
    names.truncate(names.len() - 2);
    names.push(type_name);
    names.join(".")
}
