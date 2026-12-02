use lsp_types::{Diagnostic, DiagnosticSeverity, DiagnosticTag, NumberOrString};
use proto_packet_test_lsp::LspClient;

/// Gets the code of each of the `diagnostics`.
fn codes(diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .filter_map(|diagnostic: &Diagnostic| match &diagnostic.code {
            Some(NumberOrString::String(code)) => Some(code.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn valid_file() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    assert_eq!(client.diagnostics("shapes.pps"), Vec::default());
}

#[test]
fn file_error() {
    // an error of the file alone, with its suggestion on a second line
    let mut client: LspClient = LspClient::start();
    let text: String = client.text("points.pps").replace("x: u8;", "x: u9;");
    client.open_with("points.pps", text.as_str());
    let diagnostics: Vec<Diagnostic> = client.diagnostics("points.pps");
    assert_eq!(codes(&diagnostics), ["V_UNKNOWN_TYPE"]);
    assert!(diagnostics[0].message.contains("did you mean `u8`?"));
}

#[test]
fn project_error() {
    // an error of the project, in the open file that has it, & a project with an error has no
    // warnings, like `packet check`
    let mut client: LspClient = LspClient::start();
    let text: String = client
        .text("shapes.pps")
        .replace("import points.Point;", "import points.Missing;");
    client.open_with("shapes.pps", text.as_str());
    assert_eq!(
        codes(&client.diagnostics("shapes.pps")),
        ["L_UNRESOLVED_IMPORT"]
    );
}

#[test]
fn fixed_error() {
    // a fixed error has empty diagnostics
    let mut client: LspClient = LspClient::start();
    let valid: String = client.text("points.pps");
    client.open_with("points.pps", valid.replace("x: u8;", "x: u9;").as_str());
    assert_eq!(codes(&client.diagnostics("points.pps")), ["V_UNKNOWN_TYPE"]);
    client.change("points.pps", valid.as_str());
    assert_eq!(client.diagnostics("points.pps"), Vec::default());
}

/// Gets each of the `diagnostics` of the `text`, sorted.
///
/// Each is its trimmed line, its severity, its tags & its message.
fn found(
    text: &str,
    diagnostics: &[Diagnostic],
) -> Vec<(String, DiagnosticSeverity, Vec<DiagnosticTag>, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found: Vec<(String, DiagnosticSeverity, Vec<DiagnosticTag>, String)> = diagnostics
        .iter()
        .map(|diagnostic: &Diagnostic| {
            let line: &str = lines[diagnostic.range.start.line as usize];
            (
                line.trim().to_string(),
                diagnostic.severity.expect("a severity"),
                diagnostic.tags.clone().unwrap_or_default(),
                diagnostic.message.clone(),
            )
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

#[test]
fn deprecated_type() {
    // each use of a deprecated type has a warning, & each other name of it a hint, which an
    // editor strikes through
    let mut client: LspClient = LspClient::start();
    let points: String = client
        .text("points.pps")
        .replace("struct Point {\n", "deprecated struct Point {\n");
    client.open_with("points.pps", points.as_str());
    let shapes: String = client.text("shapes.pps").replace(
        "corner: points.Point = 3;",
        "deprecated corner: points.Point = 3;",
    );
    client.open_with("shapes.pps", shapes.as_str());
    let diagnostics: Vec<Diagnostic> = client.diagnostics("shapes.pps");
    let deprecated: Vec<DiagnosticTag> = vec![DiagnosticTag::DEPRECATED];
    let hint: &str = "the type `points.Point` is deprecated";
    let expected: Vec<(String, DiagnosticSeverity, Vec<DiagnosticTag>, String)> = vec![
        (
            "center: Point = 1;".to_string(),
            DiagnosticSeverity::WARNING,
            deprecated.clone(),
            "`Shape.center` uses the deprecated type `points.Point`".to_string(),
        ),
        (
            "deprecated corner: points.Point = 3;".to_string(),
            DiagnosticSeverity::HINT,
            deprecated.clone(),
            hint.to_string(),
        ),
        (
            "import points.Point;".to_string(),
            DiagnosticSeverity::HINT,
            deprecated.clone(),
            hint.to_string(),
        ),
    ];
    assert_eq!(found(shapes.as_str(), &diagnostics), expected);
    assert_eq!(codes(&diagnostics), ["W_DEPRECATED"]);
}

#[test]
fn unused_import() {
    // an unused import has a warning, which an editor fades
    let mut client: LspClient = LspClient::start();
    let shapes: String = client
        .text("shapes.pps")
        .replace("center: Point = 1;", "center: points.Point = 1;");
    client.open_with("shapes.pps", shapes.as_str());
    let diagnostics: Vec<Diagnostic> = client.diagnostics("shapes.pps");
    let expected: Vec<(String, DiagnosticSeverity, Vec<DiagnosticTag>, String)> = vec![(
        "import points.Point;".to_string(),
        DiagnosticSeverity::WARNING,
        vec![DiagnosticTag::UNNECESSARY],
        "unused import `points.Point`".to_string(),
    )];
    assert_eq!(found(shapes.as_str(), &diagnostics), expected);
    assert_eq!(codes(&diagnostics), ["W_UNUSED_IMPORT"]);
}
