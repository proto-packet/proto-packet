//! Checks the codec of the compiler against each generated struct, message and variant.

#![no_main]

use libfuzzer_sys::fuzz_target;
use proto_packet_codec::Codec;
use proto_packet_compile::Compiler;
use proto_packet_gen::Language;
use proto_packet_gen::rust::RustGenerator;
use proto_packet_tree::{LinkedProject, QualifiedName, TypeDec, TypeTag};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

/// The schema project of the generated types.
static PROJECT: LazyLock<LinkedProject> = LazyLock::new(|| {
    let folder: &Path = &Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema");
    let compiler: Compiler = Compiler::new(Box::new(RustGenerator::default()));
    let source = compiler.project_reader().read_project(folder).unwrap();
    let (_, project, _) = compiler.link_project(source).unwrap();
    project
});

/// The codec of the schema project.
static CODEC: LazyLock<Codec<'static>> = LazyLock::new(|| Codec::new(&PROJECT));

/// The type tag of each type of the schema project, by the path of the type in Rust.
static TYPE_TAGS: LazyLock<BTreeMap<String, TypeTag>> = LazyLock::new(|| {
    PROJECT
        .type_decs()
        .map(|(name, type_dec): (QualifiedName, &TypeDec)| {
            let mod_path: String = name.to_ref().mod_path().unwrap().replace('.', "::");
            let type_name: &str = Language::Rust.type_name(type_dec);
            let path: String = format!("proto_packet_test::{mod_path}::{type_name}");
            (path, TypeTag::Named(name))
        })
        .collect()
});

/// Checks the `bytes` as an encoding and as the JSON of the `native` type.
///
/// # Note
/// - The codec must reject the bytes and the JSON that the generated type rejects.
/// - The codec must write the JSON and the bytes that the generated type writes.
macro_rules! check_type {
    ($bytes:expr, $native:ty, $ref:ty, $view:ty) => {{
        let name: &str = stringify!($native);
        let type_tag: &TypeTag = &TYPE_TAGS[name];
        let json: Option<String> = <$ref>::new($bytes)
            .ok()
            .and_then(|encoded: $ref| serde_json::to_string(&encoded.decode()).ok());
        assert_eq!(CODEC.decode(type_tag, $bytes).ok(), json, "{name}");
        if let Ok(text) = std::str::from_utf8($bytes) {
            let encoded: Option<Vec<u8>> = serde_json::from_str::<$native>(text)
                .ok()
                .and_then(|value: $native| value.encode_to_vec().ok());
            assert_eq!(CODEC.encode(type_tag, text).ok(), encoded, "{name}: {text}");
        }
    }};
}

include!(concat!(env!("OUT_DIR"), "/types.rs"));

fuzz_target!(|bytes: &[u8]| {
    if let [lo, hi, payload @ ..] = bytes {
        let selector: usize = usize::from(u16::from_le_bytes([*lo, *hi]));
        check_types(selector, payload);
    }
});
