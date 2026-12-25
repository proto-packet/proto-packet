use proto_packet_codec::{Codec, CodecError};
use proto_packet_compile::Compiler;
use proto_packet_gen::rust::RustGenerator;
use proto_packet_tree::{LinkedProject, TypeTag};
use std::path::Path;
use std::sync::LazyLock;

/// The schema project of the tests.
static PROJECT: LazyLock<LinkedProject> = LazyLock::new(|| {
    let folder: &Path = &Path::new(env!("CARGO_MANIFEST_DIR")).join("../schema");
    let compiler: Compiler = Compiler::new(Box::new(RustGenerator::default()));
    let source = compiler.project_reader().read_project(folder);
    let (_, project, _) = compiler
        .link_project(source.expect("the schema files"))
        .expect("a valid project");
    project
});

/// The codec of the schema project of the tests.
static CODEC: LazyLock<Codec<'static>> = LazyLock::new(|| Codec::new(&PROJECT));

/// Gets the codec of the schema project of the tests.
pub fn codec() -> &'static Codec<'static> {
    &CODEC
}

/// Gets the type tag with the `text`.
pub fn type_tag(text: &str) -> TypeTag {
    codec()
        .type_tag(text)
        .unwrap_or_else(|error: CodecError| panic!("{text}: {error}"))
}
