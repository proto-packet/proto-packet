use proto_packet_breaking::{BreakingChange, BreakingChecker};
use proto_packet_compile::{CompileError, Compiler, Finding, ProjectConfig, TargetWriter};
use proto_packet_gen::c::CGenerator;
use proto_packet_gen::csharp::CSharpGenerator;
use proto_packet_gen::go::GoGenerator;
use proto_packet_gen::java::JavaGenerator;
use proto_packet_gen::kotlin::KotlinGenerator;
use proto_packet_gen::rust::RustGenerator;
use proto_packet_gen::{
    GenError, GeneratedFile, GeneratedFileQueue, Generator, ProjectLayout, StructLayout,
};
use proto_packet_link::{LinkWarning, ProjectLinker};
use proto_packet_parse::{ParseErrorReason, SchemaFileTree, SchemaFormatter, TypeTagTree};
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
        .add_schema_file(ModPath::new("test").expect("the mod path is valid"), schema)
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
    let errors =
        SchemaFileTree::parse_source(deep_lists.as_str()).expect_err("the type is too deep");
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);

    let deep_options: String = format!(
        "struct Bad {{ a: {}u8{}; }}",
        "option<".repeat(TypeTagTree::MAX_DEPTH + 1),
        ">".repeat(TypeTagTree::MAX_DEPTH + 1)
    );
    let errors =
        SchemaFileTree::parse_source(deep_options.as_str()).expect_err("the type is too deep");
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);

    let deep_sets: String = format!(
        "struct Bad {{ a: {}u8{}; }}",
        "set<".repeat(TypeTagTree::MAX_DEPTH + 1),
        ">".repeat(TypeTagTree::MAX_DEPTH + 1)
    );
    let errors =
        SchemaFileTree::parse_source(deep_sets.as_str()).expect_err("the type is too deep");
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);

    let deep_maps: String = format!(
        "struct Bad {{ a: {}u8{}; }}",
        "map<u8, ".repeat(TypeTagTree::MAX_DEPTH + 1),
        ">".repeat(TypeTagTree::MAX_DEPTH + 1)
    );
    let errors =
        SchemaFileTree::parse_source(deep_maps.as_str()).expect_err("the type is too deep");
    assert_eq!(errors[0].reason(), ParseErrorReason::TypeTagTooDeep);
}

#[test]
fn rejected_characters() {
    // a character that some compilers reject is an error anywhere, and its report has its code
    for (c, code) in [
        ('\0', "U+0000"),
        ('\r', "U+000D"),
        ('\u{1B}', "U+001B"),
        ('\u{7F}', "U+007F"),
        ('\u{85}', "U+0085"),
        ('\u{2028}', "U+2028"),
        ('\u{202E}', "U+202E"),
        ('\u{2066}', "U+2066"),
        ('\u{FEFF}', "U+FEFF"),
        ('\u{FFFF}', "U+FFFF"),
    ] {
        for source in [
            format!("// A{c}comment.\nstruct A {{}}\n"),
            format!("struct A{c}{{}}\n"),
            format!("{c}struct A {{}}\n"),
        ] {
            let errors = SchemaFileTree::parse_source(source.as_str())
                .expect_err("the character is rejected");
            assert_eq!(
                errors[0].message(source.as_str()),
                format!("unrecognized character `{code}`")
            );
            let report: String = errors[0].report("a.pps", source.as_str()).to_string();
            assert!(report.contains('\u{FFFD}') && !report.contains(c));
        }
    }

    // a comment can have a text in any language, tabs and emoji, and lines can end in `\r\n`
    let source: &str =
        "// é\t你好 \u{645}\u{631}\u{200F} \u{1F468}\u{200D}\u{1F469}\r\nstruct A {}\r\n";
    assert!(SchemaFileTree::parse_source(source).is_ok());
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
    let error: GenError = RustGenerator::default()
        .check(&too_large)
        .expect_err("the struct is too large");
    assert_eq!(error.code(), "G_STRUCT_TOO_LARGE");

    let mut deep_source: String = String::from("struct S1 { value: u8; }\n");
    for level in 2..=64 {
        deep_source.push_str(&format!("struct S{level} {{ inner: S{}; }}\n", level - 1));
    }
    deep_source.push_str("struct Bad { deep: option<S64>; }\n");
    let too_deep: LinkedProject = link_single(deep_source.as_str());
    let error: GenError = RustGenerator::default()
        .check(&too_deep)
        .expect_err("the struct is too deep");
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
        let error: CompileError = writer
            .write(target.as_path(), &queue)
            .expect_err("the path is unsafe");
        assert_eq!(error.code(), "C_WRITE_FILE");
    }
    assert!(!target.exists());

    // First write succeeds and creates a generated subdirectory.
    let queue: GeneratedFileQueue = GeneratedFileQueue::default();
    queue.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    writer
        .write(target.as_path(), &queue)
        .expect("the target is new");

    // Top-level dot entries are preserved.
    let top_dot: PathBuf = target.join(".keep");
    std::fs::write(top_dot.as_path(), "keep").expect("the file is written");

    // Nested dot files and empty dot folders must be rejected without deletion.
    let nested_file: PathBuf = target.join("sub/.gitignore");
    std::fs::write(nested_file.as_path(), "*.tmp\n").expect("the file is written");
    let queue2: GeneratedFileQueue = GeneratedFileQueue::default();
    queue2.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    let error: CompileError = writer
        .write(target.as_path(), &queue2)
        .expect_err("the nested file isn't generated");
    assert_eq!(error.code(), "C_TARGET_NOT_GENERATED");
    assert!(nested_file.exists());
    std::fs::remove_file(nested_file.as_path()).expect("the file exists");

    let nested_dir: PathBuf = target.join("sub/.empty");
    std::fs::create_dir(nested_dir.as_path()).expect("the folder is new");
    let queue3: GeneratedFileQueue = GeneratedFileQueue::default();
    queue3.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    let error: CompileError = writer
        .write(target.as_path(), &queue3)
        .expect_err("the nested folder isn't generated");
    assert_eq!(error.code(), "C_TARGET_NOT_GENERATED");
    assert!(nested_dir.exists());
    std::fs::remove_dir(nested_dir.as_path()).expect("the folder is empty");

    // Removing the nested dot entries allows the compile to succeed and keeps top-level `.keep`.
    let queue4: GeneratedFileQueue = GeneratedFileQueue::default();
    queue4.push(GeneratedFile::new(
        PathBuf::from("sub/file.rs"),
        format!("{}\n", GeneratedFile::marker_line("//")),
    ));
    writer
        .write(target.as_path(), &queue4)
        .expect("the target is generated");
    assert!(top_dot.exists());
}

#[test]
fn target_writer_allows_the_files_of_python_and_macos() {
    let dir: TestDir = TestDir::new("target-writer-other-files");
    let target: PathBuf = dir.path().join("out");
    let writer: TargetWriter = TargetWriter::default();
    let write = |text: &str| -> Result<(), CompileError> {
        let queue: GeneratedFileQueue = GeneratedFileQueue::default();
        queue.push(GeneratedFile::new(
            PathBuf::from("sub/file.py"),
            format!("{}\n{text}", GeneratedFile::marker_line("#")),
        ));
        writer.write(target.as_path(), &queue)
    };
    write("a = 1\n").expect("the target is new");

    let caches: [PathBuf; 2] = [target.join("__pycache__"), target.join("sub/__pycache__")];
    for cache in &caches {
        std::fs::create_dir(cache.as_path()).expect("the folder is new");
        std::fs::write(cache.join("file.cpython-313.pyc"), [0xFF; 16])
            .expect("the file is written");
    }
    let folder_file: PathBuf = target.join("sub/.DS_Store");
    std::fs::write(folder_file.as_path(), [0xFF; 16]).expect("the file is written");

    // Nothing is written if nothing changed, so the files stay.
    write("a = 1\n").expect("nothing changed");
    assert!(caches.iter().all(|cache: &PathBuf| cache.exists()));
    assert!(folder_file.exists());

    // Any other file in a cache is rejected without deletion.
    let other: PathBuf = caches[1].join("notes.txt");
    std::fs::write(other.as_path(), "notes").expect("the file is written");
    let error: CompileError = write("a = 2\n").expect_err("the cache has another file");
    assert_eq!(error.code(), "C_TARGET_NOT_GENERATED");
    assert!(other.exists());
    std::fs::remove_file(other.as_path()).expect("the file exists");

    // A change replaces the folder, without the compiled code of the earlier files.
    write("a = 2\n").expect("the target is generated");
    assert!(!caches.iter().any(|cache: &PathBuf| cache.exists()));
    let text: String =
        std::fs::read_to_string(target.join("sub/file.py")).expect("the file is readable");
    assert!(text.ends_with("a = 2\n"));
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

/// Links multiple schema files into a project.
fn link_files(files: &[(&str, &str)]) -> (LinkedProject, Vec<LinkWarning>) {
    let mut project: Project = Project::default();
    for (mod_path, source) in files {
        let parsed: SchemaFileTree = SchemaFileTree::parse_source(source).expect("parse schema");
        let schema: SchemaFile = SchemaFileValidator::new(source, &["rust"])
            .validate(&parsed)
            .expect("validate schema");
        project
            .add_schema_file(
                ModPath::new(*mod_path).expect("the mod path is valid"),
                schema,
            )
            .expect("add schema");
    }
    ProjectLinker::default()
        .link(project)
        .expect("link project")
}

#[test]
fn breaking_checker_field_tag_changed_and_enum_case_collision() {
    let old_msg: &str = "message Item {\n    id: u32 = 1;\n    size: u8 = 2;\n}\n";
    let new_msg: &str =
        "message Item {\n    reserved 2;\n    id: u32 = 1;\n    size: string = 3;\n}\n";
    let old_project: LinkedProject = link_single(old_msg);
    let new_project: LinkedProject = link_single(new_msg);

    let changes: Vec<BreakingChange> = BreakingChecker::default().check(&old_project, &new_project);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].code(), "B_FIELD_TAG_CHANGED");
    let span = changes[0].span_in(new_msg).expect("field span");
    assert_eq!(span.text(new_msg), "size");

    let ignored: Vec<BreakingChange> = BreakingChecker::default()
        .with_renames_breaking(false)
        .check(&old_project, &new_project);
    assert!(ignored.is_empty());

    let old_enum: &str = "enum Status {\n    Ok = 1;\n    Err = 2;\n}\n";
    let new_enum: &str = "enum Status {\n    Ok = 2;\n}\n";
    let old_project: LinkedProject = link_single(old_enum);
    let new_project: LinkedProject = link_single(new_enum);

    let changes: Vec<BreakingChange> = BreakingChecker::default().check(&old_project, &new_project);
    let codes: Vec<&str> = changes.iter().map(BreakingChange::code).collect();
    assert_eq!(codes, ["B_CASE_TAG_CHANGED", "B_CASE_REMOVED"]);

    let ignored: Vec<BreakingChange> = BreakingChecker::default()
        .with_renames_breaking(false)
        .check(&old_project, &new_project);
    let ignored_codes: Vec<&str> = ignored.iter().map(BreakingChange::code).collect();
    assert_eq!(ignored_codes, ["B_CASE_TAG_CHANGED", "B_CASE_REMOVED"]);
}

#[test]
fn array_too_large_rejected_everywhere() {
    let cases: &[(&str, &str)] = &[
        (
            "message M { a: [1000000000]u64 = 1; }\n",
            "C_ARRAY_TOO_LARGE",
        ),
        (
            "variant V { A: [1000000000]u64 = 1; }\n",
            "C_ARRAY_TOO_LARGE",
        ),
        (
            "service S { call: [1000000000]u64 returns u8; }\n",
            "C_ARRAY_TOO_LARGE",
        ),
        ("struct S { a: [][1000000000]u64; }\n", "C_ARRAY_TOO_LARGE"),
        (
            "message M { a: [2000000000]string = 1; }\n",
            "C_ARRAY_TOO_LARGE",
        ),
        (
            "struct Empty {}\nmessage M { a: [4294967295]Empty = 1; }\n",
            "C_ARRAY_TOO_LARGE",
        ),
        (
            "struct Empty {}\nmessage M { a: [1000][1000]Empty = 1; }\n",
            "C_ARRAY_TOO_LARGE",
        ),
        (
            "struct Bad { a: [4294967295]u128; }\n",
            "C_STRUCT_TOO_LARGE",
        ),
    ];
    for (index, (source, expected_code)) in cases.iter().enumerate() {
        let dir: TestDir = TestDir::new(&format!("array-limit-{index}"));
        std::fs::write(dir.path().join("schema.pps"), source).expect("the file is written");
        let compiler: Compiler = Compiler::new(Box::new(RustGenerator::default()));
        let error: CompileError = compiler
            .check(dir.path())
            .expect_err("the type is too large");
        assert_eq!(error.code(), *expected_code, "source: {source}");
    }

    let ok_dir: TestDir = TestDir::new("array-limit-ok");
    std::fs::write(
        ok_dir.path().join("schema.pps"),
        "struct Empty {}\nmessage M { a: [65536]Empty = 1; }\n",
    )
    .expect("the file is written");
    Compiler::new(Box::new(RustGenerator::default()))
        .check(ok_dir.path())
        .expect("within zero-sized limit");
}

#[test]
fn parser_recovery_and_formatter_import_comment() {
    let config_err: &str =
        "struct S {\n    a: u8 {\n        config bad = ;\n    };\n    b: u16;\n}\n";
    let (tree, errors) = SchemaFileTree::parse_source_partial(config_err);
    assert!(!errors.is_empty());
    assert_eq!(tree.type_decs.len(), 1);
    let members: Vec<&str> = tree.type_decs[0]
        .members()
        .into_iter()
        .map(|member| member.member_name().text(config_err))
        .collect();
    assert_eq!(members, ["b"]);

    let type_err: &str = "struct Bad\nstruct Good {\n    x: u8;\n}\n";
    let (tree, errors) = SchemaFileTree::parse_source_partial(type_err);
    assert!(!errors.is_empty());
    let names: Vec<&str> = tree
        .type_decs
        .iter()
        .map(|dec| dec.type_name().text(type_err))
        .collect();
    assert_eq!(names, ["Good"]);

    let commented_import: &str =
        "// Leading comment.\nimport a.Foo;\n\nstruct S {\n    x: u8;\n}\n";
    let formatted: String = SchemaFormatter
        .format(commented_import)
        .expect("the schema is valid");
    assert_eq!(formatted, commented_import);
}

#[test]
fn duplicate_import_alias_spans() {
    let points: &str = "deprecated struct Point {\n    x: u8;\n}\n";
    let main_alias_used: &str = "\
import points.Point;
import points.Point as Pt;

struct Holder {
    p: Pt;
}
";
    let (_, warnings) = link_files(&[("points", points), ("main", main_alias_used)]);
    let unused = warnings
        .iter()
        .find(|warning| matches!(warning, LinkWarning::UnusedImport { .. }))
        .expect("unused import warning");
    let unused_span = unused.span_in(main_alias_used).expect("unused span");
    let second_import_offset: u32 = main_alias_used
        .find("import points.Point as Pt;")
        .expect("the source has the import") as u32;
    assert!(unused_span.offset() < second_import_offset);
    assert_eq!(unused_span.text(main_alias_used), "points.Point");

    let deprecated = warnings
        .iter()
        .find(|warning| matches!(warning, LinkWarning::DeprecatedType { .. }))
        .expect("deprecated warning");
    let dep_span = deprecated
        .span_in(main_alias_used)
        .expect("deprecated span");
    assert_eq!(dep_span.text(main_alias_used), "Pt");

    let main_plain_used: &str = "\
import points.Point;
import points.Point as Pt;

struct Holder {
    p: Point;
}
";
    let (_, warnings) = link_files(&[("points", points), ("main", main_plain_used)]);
    let unused = warnings
        .iter()
        .find(|warning| matches!(warning, LinkWarning::UnusedImport { .. }))
        .expect("unused alias warning");
    let unused_span = unused.span_in(main_plain_used).expect("unused alias span");
    let second_import_offset: u32 = main_plain_used
        .find("import points.Point as Pt;")
        .expect("the source has the import") as u32;
    assert!(unused_span.offset() > second_import_offset);
    assert_eq!(unused_span.text(main_plain_used), "points.Point");
}

#[test]
fn rust_codegen_checks_and_hygiene() {
    let prelude_collision: LinkedProject = link_single("struct As { x: u32; }\n");
    let error: GenError = RustGenerator::default()
        .check(&prelude_collision)
        .expect_err("the type name is reserved");
    assert_eq!(error.code(), "G_RESERVED_TYPE_NAME");

    let (sibling_collision, _) = link_files(&[
        ("fooBar", "struct A { x: u8; }\n"),
        ("foobar", "struct B { x: u8; }\n"),
    ]);
    let error: GenError = RustGenerator::default()
        .check(&sibling_collision)
        .expect_err("the mod paths conflict");
    assert_eq!(error.code(), "G_MOD_PATH_CONFLICT");

    let (nested_collision, _) = link_files(&[
        ("fooBar", "struct A { x: u8; }\n"),
        ("foobar.child", "struct B { x: u8; }\n"),
    ]);
    let error: GenError = RustGenerator::default()
        .check(&nested_collision)
        .expect_err("the mod paths conflict");
    assert_eq!(error.code(), "G_MOD_PATH_CONFLICT");

    let (hygiene_project, _) = link_files(&[
        ("support", "struct Item { x: u8; }\n"),
        (
            "api",
            "\
import support.Item;

struct ID {
    x: u8;
}

struct HTTPServer {
    item: Item;
    other: Item;
}

service Ops {
    into: Item returns u8;
    try_into: u8 returns Item;
}
",
        ),
    ]);
    let generator: RustGenerator = RustGenerator::default();
    generator.check(&hygiene_project).expect("valid schema");
    let queue: GeneratedFileQueue = GeneratedFileQueue::default();
    generator
        .generate(&hygiene_project, &queue)
        .expect("generate rust");
    let files: Vec<GeneratedFile> = std::iter::from_fn(|| queue.pop()).collect();

    let id_file = files
        .iter()
        .find(|file| file.path().ends_with("id/id.rs"))
        .expect("ID generated file");
    assert!(
        id_file
            .content()
            .contains("#![allow(non_camel_case_types)]")
    );

    let http_file = files
        .iter()
        .find(|file| file.path().ends_with("http_server/http_server.rs"))
        .expect("HTTPServer generated file");
    assert!(
        http_file
            .content()
            .contains("#![allow(non_camel_case_types)]")
    );
    assert!(http_file.content().contains("crate::support::Item"));

    let ops_file = files
        .iter()
        .find(|file| file.path().ends_with("ops.rs"))
        .expect("Ops generated file");
    assert!(ops_file.content().contains("pub async fn into_("));
    assert!(ops_file.content().contains("pub async fn try_into_("));

    // Every emitted `use proto_packet::support;` must be followed by a local `support::` call.
    for file in &files {
        let content: &str = file.content();
        let needle: &str = "use proto_packet::support;";
        let mut search: usize = 0;
        while let Some(pos) = content[search..].find(needle) {
            let after: &str = &content[search + pos + needle.len()..];
            let block_end: usize = after.find("\n    }").unwrap_or(after.len());
            let body: &str = &after[..block_end];
            let has_local_support: bool = body.match_indices("support::").any(|(idx, _)| {
                idx == 0 || {
                    let prev: u8 = body.as_bytes()[idx - 1];
                    prev != b':' && prev != b'_' && !prev.is_ascii_alphanumeric()
                }
            });
            assert!(
                has_local_support,
                "unused `use proto_packet::support;` in {}",
                file.path().display()
            );
            search += pos + needle.len();
        }
    }
}

#[test]
fn rust_config() {
    let config: ProjectConfig = ProjectConfig::from_yaml("").expect("empty config");
    assert!(config.rust().generator().has_writers());
    assert!(!config.rust().generator().is_serde());

    let yaml: &str = "rust:\n  serde: true\n  serde_feature: json\n  writers: false\n";
    let config: ProjectConfig = ProjectConfig::from_yaml(yaml).expect("rust config");
    let generator: RustGenerator = config.rust().generator();
    assert!(generator.is_serde());
    assert_eq!(generator.serde_feature(), Some("json"));
    assert!(!generator.has_writers());
    let text: String = config.to_yaml().expect("config text");
    assert_eq!(ProjectConfig::from_yaml(text.as_str()).ok(), Some(config));

    for yaml in [
        "rust:\n  serde_feature: bad\"quote\n",
        "rust:\n  unknown: true\n",
    ] {
        assert!(ProjectConfig::from_yaml(yaml).is_err(), "{yaml}");
    }
}

#[test]
fn rust_writer_names() {
    let project: LinkedProject = link_single("struct Point {}\n\nstruct PointBuf {}\n");
    let generator: RustGenerator = RustGenerator::default();
    assert!(generator.check(&project).is_err());
    assert!(generator.with_writers(false).check(&project).is_ok());
}
