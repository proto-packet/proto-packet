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
    let no_args = Command::new(packet_bin()).arg("fmt").output().unwrap();
    assert!(!no_args.status.success());

    let dir: TempDir = TempDir::new("fmt");
    let file: PathBuf = dir.path().join("sample.pps");
    std::fs::write(file.as_path(), "struct A{x:u8;}\n").unwrap();

    let output = Command::new(packet_bin())
        .arg("fmt")
        .arg(dir.path())
        .arg(file.as_path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let formatted: String = std::fs::read_to_string(file.as_path()).unwrap();
    assert_eq!(formatted, "struct A {\n    x: u8;\n}\n");

    let entries: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, ["sample.pps"]);
}

#[test]
fn check_supports_lang_package_and_serde() {
    let dir: TempDir = TempDir::new("check");
    std::fs::write(dir.path().join("sample.pps"), "struct A {\n    x: u8;\n}\n").unwrap();

    let rust_check = Command::new(packet_bin())
        .args(["check", "--lang", "rust", "--serde"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(
        rust_check.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&rust_check.stderr)
    );

    let c_check = Command::new(packet_bin())
        .args(["check", "--lang", "c", "--package", "demo"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(
        c_check.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&c_check.stderr)
    );

    let bad_pkg = Command::new(packet_bin())
        .args(["check", "--lang", "c", "--package", "../evil"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(!bad_pkg.status.success());
}
