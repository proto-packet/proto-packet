use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// Counter for unique temporary test folders.
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// A temporary test folder that is removed on drop.
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let id: u64 = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path: PathBuf =
            std::env::temp_dir().join(format!("pp-cli-test-{name}-{}-{id}", std::process::id()));
        std::fs::create_dir_all(path.as_path()).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        self.path.as_path()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.path.as_path());
    }
}

/// Gets the compiled `packet` binary path.
fn packet_bin() -> &'static str {
    env!("CARGO_BIN_EXE_packet")
}

#[test]
fn fmt_requires_paths_and_deduplicates_atomically() {
    let no_args = Command::new(packet_bin())
        .arg("fmt")
        .output()
        .expect("the command runs");
    assert!(!no_args.status.success());

    let dir: TempDir = TempDir::new("fmt");
    let file: PathBuf = dir.path().join("sample.pps");
    std::fs::write(file.as_path(), "struct A{x:u8;}\n").expect("the file is written");

    let output = Command::new(packet_bin())
        .arg("fmt")
        .arg(dir.path())
        .arg(file.as_path())
        .output()
        .expect("the command runs");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let formatted: String = std::fs::read_to_string(file.as_path()).expect("the file is readable");
    assert_eq!(formatted, "struct A {\n    x: u8;\n}\n");

    let entries: Vec<String> = std::fs::read_dir(dir.path())
        .expect("the folder is readable")
        .map(|entry| {
            entry
                .expect("the entry is readable")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(entries, ["sample.pps"]);
}

#[test]
fn check_supports_lang_package_and_serde() {
    let dir: TempDir = TempDir::new("check");
    std::fs::write(dir.path().join("sample.pps"), "struct A {\n    x: u8;\n}\n")
        .expect("the file is written");

    let rust_check = Command::new(packet_bin())
        .args(["check", "--lang", "rust", "--serde"])
        .arg(dir.path())
        .output()
        .expect("the command runs");
    assert!(
        rust_check.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&rust_check.stderr)
    );

    let c_check = Command::new(packet_bin())
        .args(["check", "--lang", "c", "--package", "demo"])
        .arg(dir.path())
        .output()
        .expect("the command runs");
    assert!(
        c_check.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&c_check.stderr)
    );

    let bad_pkg = Command::new(packet_bin())
        .args(["check", "--lang", "c", "--package", "../evil"])
        .arg(dir.path())
        .output()
        .expect("the command runs");
    assert!(!bad_pkg.status.success());
}

#[test]
fn coroutines_are_only_cpp_and_kotlin() {
    let dir: TempDir = TempDir::new("coroutines");
    let file: PathBuf = dir.path().join("pinger.pps");
    std::fs::write(
        file.as_path(),
        "service Pinger {\n    ping: u32 returns u32;\n}\n",
    )
    .expect("the file is written");

    let generate = |lang: &str| {
        Command::new(packet_bin())
            .args(["gen", "--lang", lang, "--coroutines"])
            .arg(file.as_path())
            .output()
            .expect("the command runs")
    };
    let kotlin = generate("kotlin");
    let stdout: String = String::from_utf8_lossy(&kotlin.stdout).to_string();
    assert!(kotlin.status.success());
    assert!(stdout.contains("suspend fun ping("), "stdout: {stdout}");

    let cpp = generate("cpp");
    let stdout: String = String::from_utf8_lossy(&cpp.stdout).to_string();
    assert!(cpp.status.success());
    let call: &str = "proto_packet::Task<proto_packet::ServiceResult<std::uint32_t>> ping(";
    assert!(stdout.contains(call), "stdout: {stdout}");

    for lang in ["java", "rust"] {
        let other = generate(lang);
        assert!(!other.status.success());
        let stderr: String = String::from_utf8_lossy(&other.stderr).to_string();
        assert!(stderr.contains("CLI_UNUSED_OPTION"), "stderr: {stderr}");
    }
}

#[test]
fn json_types_need_no_runtime_and_are_only_typescript() {
    let dir: TempDir = TempDir::new("json-types");
    let source: PathBuf = dir.path().join("schema");
    let target: PathBuf = dir.path().join("target");
    std::fs::create_dir(source.as_path()).expect("the folder is new");
    std::fs::write(
        source.join("sample.pps"),
        "// A sample.\nstruct Sample {\n    wide_id: u64;\n    note: option<string>;\n}\n",
    )
    .expect("the file is written");
    std::fs::write(source.join("greeter.pps"), "service Greeter {}\n")
        .expect("the file is written");

    let compile = Command::new(packet_bin())
        .args(["compile", "--lang", "typescript", "--json-types"])
        .args([source.as_path(), target.as_path()])
        .output()
        .expect("the command runs");
    assert!(
        compile.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let sample: String =
        std::fs::read_to_string(target.join("sample.ts")).expect("the file is readable");
    assert_eq!(
        sample,
        "// @generated by packet, the ProtoPacket compiler.\n\n/** A sample. */\n\
         export interface Sample {\n  wide_id: string;\n  note?: string;\n}\n"
    );
    assert!(!target.join("greeter.ts").exists());

    for lang in ["rust", "javascript"] {
        let check = Command::new(packet_bin())
            .args(["check", "--lang", lang, "--json-types"])
            .arg(source.as_path())
            .output()
            .expect("the command runs");
        assert!(!check.status.success());
        let stderr: String = String::from_utf8_lossy(&check.stderr).to_string();
        assert!(stderr.contains("CLI_UNUSED_OPTION"), "stderr: {stderr}");
    }
}
