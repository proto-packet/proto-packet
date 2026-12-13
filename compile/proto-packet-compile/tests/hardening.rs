use proto_packet_compile::{CompileError, TargetWriter};
use proto_packet_gen::c::CGenerator;
use proto_packet_gen::csharp::CSharpGenerator;
use proto_packet_gen::go::GoGenerator;
use proto_packet_gen::java::JavaGenerator;
use proto_packet_gen::kotlin::KotlinGenerator;
use proto_packet_gen::rust::RustGenerator;
use proto_packet_gen::{
    GenError, GeneratedFile, GeneratedFileQueue, Generator, ProjectLayout, StructLayout,
};
use proto_packet_link::ProjectLinker;
use proto_packet_parse::{ParseErrorReason, SchemaFileTree, TypeTagTree};
use proto_packet_tree::{LinkedProject, ModPath, Project, SchemaFile, TypeDec};
use proto_packet_validate::SchemaFileValidator;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Counter for unique test directories.
static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(0);

/// Parses, validates, and links a single schema source into a linked project.
fn link_single(source: &str) -> LinkedProject {
    let parsed: SchemaFileTree = SchemaFileTree::parse_source(source).expect("parse schema");
    let schema: SchemaFile = SchemaFileValidator::new(source, &[])
        .validate(&parsed)
        .expect("validate schema");
    let mut project: Project = Project::default();
    project
        .add_schema_file(ModPath::new("test").unwrap(), schema)
        .expect("add schema");
    let (linked, _): (LinkedProject, _) = ProjectLinker::default()
        .link(project)
        .expect("link project");
    linked
}

/// Creates a unique temporary directory that is removed on drop.
struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        let id: u64 = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let path: PathBuf = std::env::temp_dir().join(format!(
            "pp-compile-test-{name}-{}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(path.as_path()).expect("create test dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        self.path.as_path()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.path.as_path());
    }
}

#[test]
fn type_tag_recursion_cap() {
    let ok_lists: String = format!(
        "struct Ok {{ a: {}u8; }}",
        "[]".repeat(TypeTagTree::MAX_DEPTH)
    );
    assert!(SchemaFileTree::parse_source(ok_lists.as_str()).is_ok());

    let deep_lists: String = format!(
        "struct Bad {{ a: {}u8; }}",
        "[]".repeat(TypeTagTree::MAX_DEPTH + 1)
    );
    let errors = SchemaFileTree::parse_source(deep_lists.as_str()).unwrap_err();
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);

    let deep_options: String = format!(
        "struct Bad {{ a: {}u8{}; }}",
        "option<".repeat(TypeTagTree::MAX_DEPTH + 1),
        ">".repeat(TypeTagTree::MAX_DEPTH + 1)
    );
    let errors = SchemaFileTree::parse_source(deep_options.as_str()).unwrap_err();
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);

    let deep_sets: String = format!(
        "struct Bad {{ a: {}u8{}; }}",
        "set<".repeat(TypeTagTree::MAX_DEPTH + 1),
        ">".repeat(TypeTagTree::MAX_DEPTH + 1)
    );
    let errors = SchemaFileTree::parse_source(deep_sets.as_str()).unwrap_err();
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);

    let deep_maps: String = format!(
        "struct Bad {{ a: {}u8{}; }}",
        "map<u8, ".repeat(TypeTagTree::MAX_DEPTH + 1),
        ">".repeat(TypeTagTree::MAX_DEPTH + 1)
    );
    let errors = SchemaFileTree::parse_source(deep_maps.as_str()).unwrap_err();
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);
}

#[test]
fn struct_layout_handles_saturated_sizes_without_panic() {
    let source: &str = "\
        struct Huge1 { a: [4294967295]u128; }\n\
        struct Huge2 { a: [4294967295]Huge1; b: bool; c: option<u8>; }\n";
    let project: LinkedProject = link_single(source);
    let project_layout: ProjectLayout = ProjectLayout::new(&project);

    for (_, type_dec) in project.type_decs() {
        if let TypeDec::Struct(structure) = type_dec {
            let layout: StructLayout = StructLayout::new(&project_layout, structure);
            assert!(layout.is_too_large());
            let bits = layout.bits();
            assert_eq!(bits.len(), layout.bits_size());
        }
    }
}

#[test]
fn rust_generator_check_enforces_struct_limits() {
    let too_large: LinkedProject = link_single("struct Bad { a: [4294967295]u128; }");
    let error: GenError = RustGenerator::default().check(&too_large).unwrap_err();
    assert_eq!(error.code(), "G_STRUCT_TOO_LARGE");

    let mut deep_source: String = String::from("struct S1 { value: u8; }\n");
    for level in 2..=64 {
        deep_source.push_str(&format!("struct S{level} {{ inner: S{}; }}\n", level - 1));
    }
    deep_source.push_str("struct Bad { deep: option<S64>; }\n");
    let too_deep: LinkedProject = link_single(deep_source.as_str());
    let error: GenError = RustGenerator::default().check(&too_deep).unwrap_err();
    assert_eq!(error.code(), "G_STRUCT_TOO_DEEP");
}

#[test]
fn target_writer_rejects_unsafe_paths_and_nested_dot_entries() {
    let dir: TestDir = TestDir::new("target-writer");
    let target: PathBuf = dir.path().join("out");

    let writer: TargetWriter = TargetWriter::default();

    for bad_path in ["../escape.rs", "/tmp/escape.rs", "", "sub/../escape.rs"] {
        let queue: GeneratedFileQueue = GeneratedFileQueue::default();
        queue.push(GeneratedFile::new(
            PathBuf::from(bad_path),
            format!("{}\n", GeneratedFile::marker_line("//")),
        ));
        let error: CompileError = writer.write(target.as_path(), &queue).unwrap_err();
        assert_eq!(error.code(), "C_WRITE_FILE");
    }
    assert!(!target.exists());

    // First write succeeds and creates a generated subdirectory.
    let queue: GeneratedFileQueue = GeneratedFileQueue::default();
    queue.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    writer.write(target.as_path(), &queue).unwrap();

    // Top-level dot entries are preserved.
    let top_dot: PathBuf = target.join(".keep");
    std::fs::write(top_dot.as_path(), "keep").unwrap();

    // Nested dot files and empty dot folders must be rejected without deletion.
    let nested_file: PathBuf = target.join("sub/.gitignore");
    std::fs::write(nested_file.as_path(), "*.tmp\n").unwrap();
    let queue2: GeneratedFileQueue = GeneratedFileQueue::default();
    queue2.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    let error: CompileError = writer.write(target.as_path(), &queue2).unwrap_err();
    assert_eq!(error.code(), "C_TARGET_NOT_GENERATED");
    assert!(nested_file.exists());
    std::fs::remove_file(nested_file.as_path()).unwrap();

    let nested_dir: PathBuf = target.join("sub/.empty");
    std::fs::create_dir(nested_dir.as_path()).unwrap();
    let queue3: GeneratedFileQueue = GeneratedFileQueue::default();
    queue3.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    let error: CompileError = writer.write(target.as_path(), &queue3).unwrap_err();
    assert_eq!(error.code(), "C_TARGET_NOT_GENERATED");
    assert!(nested_dir.exists());
    std::fs::remove_dir(nested_dir.as_path()).unwrap();

    // Removing the nested dot entries allows the compile to succeed and keeps top-level `.keep`.
    let queue4: GeneratedFileQueue = GeneratedFileQueue::default();
    queue4.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    writer.write(target.as_path(), &queue4).unwrap();
    assert!(top_dot.exists());
}

#[test]
fn package_validators_reject_traversal_and_accept_valid_names() {
    assert!(CGenerator::is_package("test"));
    assert!(CGenerator::is_package("app_v2"));
    assert!(!CGenerator::is_package("../evil"));
    assert!(!CGenerator::is_package("/tmp/evil"));
    assert!(!CGenerator::is_package("a__b"));
    assert!(!CGenerator::is_package(""));

    assert!(CSharpGenerator::is_namespace("ProtoPacket.Test"));
    assert!(!CSharpGenerator::is_namespace("ProtoPacket..Test"));
    assert!(!CSharpGenerator::is_namespace("../evil"));
    assert!(!CSharpGenerator::is_namespace(""));

    assert!(GoGenerator::is_import_path(
        "github.com/proto-packet/proto-packet/test/test-go/schema"
    ));
    assert!(GoGenerator::is_import_path("example.com/names/gen"));
    assert!(!GoGenerator::is_import_path("../evil"));
    assert!(!GoGenerator::is_import_path("/etc/passwd"));
    assert!(!GoGenerator::is_import_path("example.com/../evil"));
    assert!(!GoGenerator::is_import_path("example.com/.hidden"));
    assert!(!GoGenerator::is_import_path("example.com//gen"));
    assert!(!GoGenerator::is_import_path(""));

    assert!(JavaGenerator::is_package("io.github.protopacket.test"));
    assert!(!JavaGenerator::is_package("foo/../../../evil"));
    assert!(!JavaGenerator::is_package("com..example"));
    assert!(!JavaGenerator::is_package(""));

    assert!(KotlinGenerator::is_package("io.github.protopacket.test"));
    assert!(!KotlinGenerator::is_package("foo/../../../evil"));
    assert!(!KotlinGenerator::is_package("com..example"));
    assert!(!KotlinGenerator::is_package(""));
}
