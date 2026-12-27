use crate::SchemaBuild;
use clerr::Report;
use std::path::Path;

/// Compiles the project in the `source` folder to the code that `proto_packet::include_schema!`
/// includes.
///
/// # Note
/// - It is called from a build script, whose crate has the `source` folder.
/// - An error in the project is printed and ends the build script.
///
/// # Panics
/// - Panics if it isn't called from a build script.
pub fn compile<P>(source: P)
where
    P: AsRef<Path>,
{
    let out_dir = std::env::var_os("OUT_DIR").expect("expected a build script, which has OUT_DIR");
    let build: SchemaBuild = SchemaBuild::new(source.as_ref(), Path::new(&out_dir));
    if let Err(reports) = build.run() {
        let reports: Vec<String> = reports.iter().map(Report::to_string).collect();
        eprintln!("{}", reports.join("\n\n"));
        std::process::exit(1);
    }
}
