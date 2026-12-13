//! Checks linking and breaking-change detection on arbitrary schema projects.

#![no_main]

use libfuzzer_sys::fuzz_target;
use proto_packet_breaking::BreakingChecker;
use proto_packet_link::ProjectLinker;
use proto_packet_parse::SchemaFileTree;
use proto_packet_tree::{LinkedProject, ModPath, Project, SchemaFile};
use proto_packet_validate::SchemaFileValidator;

/// The config mods accepted during validation.
const CONFIG_MODS: [&str; 1] = ["rust"];

/// Parses, validates, and links up to 8 schema files split by `0x1f`.
fn link_project(bytes: &[u8]) -> Option<LinkedProject> {
    let mut project: Project = Project::default();
    for (index, part) in bytes.split(|byte: &u8| *byte == 0x1f).take(8).enumerate() {
        let source: &str = std::str::from_utf8(part).ok()?;
        let tree: SchemaFileTree = SchemaFileTree::parse_source(source).ok()?;
        let file: SchemaFile = SchemaFileValidator::new(source, &CONFIG_MODS)
            .validate(&tree)
            .ok()?;
        let mod_path: ModPath = ModPath::new(format!("mod_{index}")).unwrap();
        project.add_schema_file(mod_path, file).ok()?;
    }
    let (linked, _warnings) = ProjectLinker::default().link(project).ok()?;
    Some(linked)
}

fuzz_target!(|bytes: &[u8]| {
    let (old_bytes, new_bytes): (&[u8], &[u8]) = match bytes.iter().position(|byte: &u8| *byte == 0)
    {
        Some(pos) => (&bytes[..pos], &bytes[pos + 1..]),
        None => (bytes, bytes),
    };
    let old: Option<LinkedProject> = link_project(old_bytes);
    let new: Option<LinkedProject> = link_project(new_bytes);
    if let Some(old) = old {
        let strict: BreakingChecker = BreakingChecker::default();
        assert!(strict.check(&old, &old).is_empty());
        if let Some(new) = new {
            let strict_changes = strict.check(&old, &new);
            let relaxed_changes = strict.with_renames_breaking(false).check(&old, &new);
            assert!(relaxed_changes.len() <= strict_changes.len());
        }
    }
});
