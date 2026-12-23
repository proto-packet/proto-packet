use lsp_types::{
    Diagnostic, DiagnosticSeverity, DiagnosticTag, NumberOrString, PublishDiagnosticsParams,
};
use proto_packet_test_lsp::{LspClient, range_text};

/// A diagnostic: the text it is at, its code, its severity, its tags and its message.
type Found = (
    String,
    String,
    DiagnosticSeverity,
    Vec<DiagnosticTag>,
    String,
);

/// Gets each of the `diagnostics` of the `text`, in the order of their places.
///
/// # Note
/// - A diagnostic without a code has an empty one.
fn found(text: &str, diagnostics: &[Diagnostic]) -> Vec<Found> {
    let mut diagnostics: Vec<&Diagnostic> = diagnostics.iter().collect();
    diagnostics.sort_by_key(|diagnostic: &&Diagnostic| {
        let start: lsp_types::Position = diagnostic.range.start;
        (start.line, start.character)
    });
    diagnostics
        .into_iter()
        .map(|diagnostic: &Diagnostic| {
            assert_eq!(diagnostic.source.as_deref(), Some("packet"));
            let code: String = match &diagnostic.code {
                Some(NumberOrString::String(code)) => code.clone(),
                Some(NumberOrString::Number(code)) => code.to_string(),
                None => String::default(),
            };
            (
                range_text(text, diagnostic.range).to_string(),
                code,
                diagnostic.severity.expect("a severity"),
                diagnostic.tags.clone().unwrap_or_default(),
                diagnostic.message.clone(),
            )
        })
        .collect()
}

/// Gets the code of each of the `diagnostics`, where one without a code has an empty one.
fn codes(diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|diagnostic: &Diagnostic| match &diagnostic.code {
            Some(NumberOrString::String(code)) => code.clone(),
            _ => String::default(),
        })
        .collect()
}

/// Creates the error with the `code` and the `message` at the `text`.
fn error(text: &str, code: &str, message: &str) -> Found {
    (
        text.to_string(),
        code.to_string(),
        DiagnosticSeverity::ERROR,
        Vec::default(),
        message.to_string(),
    )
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
    let expected: Found = error(
        "u9",
        "V_UNKNOWN_TYPE",
        "unknown type `u9`\ndid you mean `u8`?",
    );
    assert_eq!(found(text.as_str(), &diagnostics), [expected]);
}

#[test]
fn parse_error() {
    // a file that can't be parsed has only its parse errors
    let mut client: LspClient = LspClient::start();
    let text: String = client.text("points.pps").replace("x: u8;", "x: u9");
    client.open_with("points.pps", text.as_str());
    let diagnostics: Vec<Diagnostic> = client.diagnostics("points.pps");
    let expected: Found = error("u9", "P_EXPECTED_SEMICOLON", "expected a `;`, found `y`");
    assert_eq!(found(text.as_str(), &diagnostics), [expected]);
}

#[test]
fn error_after_wide_chars() {
    // a column counts UTF-16 code units, so a char past the basic plane is two
    let mut client: LspClient = LspClient::start();
    let text: &str = "struct Point {\n    config rust.name = \"é𝄞\"; x: u9;\n}\n";
    client.open_with("points.pps", text);
    let diagnostics: Vec<Diagnostic> = client.diagnostics("points.pps");
    assert_eq!(diagnostics[0].range.start.character, 33);
    let expected: Found = error(
        "u9",
        "V_UNKNOWN_TYPE",
        "unknown type `u9`\ndid you mean `u8`?",
    );
    assert_eq!(found(text, &diagnostics), [expected]);
}

#[test]
fn project_error() {
    // an error of the project, in the open file that has it
    let mut client: LspClient = LspClient::start();
    let unused: String = client
        .text("shapes.pps")
        .replace("center: Point = 1;", "center: points.Point = 1;");
    client.open_with("shapes.pps", unused.as_str());
    assert_eq!(
        codes(&client.diagnostics("shapes.pps")),
        ["W_UNUSED_IMPORT"]
    );

    // a project with an error has no warnings, like `packet check`
    let text: String = unused.replace("corner: points.Point = 3;", "corner: points.Missing = 3;");
    client.change("shapes.pps", text.as_str());
    let diagnostics: Vec<Diagnostic> = client.diagnostics("shapes.pps");
    let expected: Found = error(
        "points.Missing",
        "L_UNRESOLVED_TYPE",
        "unresolved type `points.Missing` of `Shape.corner`",
    );
    assert_eq!(found(text.as_str(), &diagnostics), [expected]);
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

#[test]
fn file_that_is_not_open() {
    // an error of the project in a file that isn't open is published without a version
    let mut client: LspClient = LspClient::start();
    let valid: String = client.text("points.pps");
    let renamed: String = valid.replace("struct Point {", "struct Spot {");
    client.open_with("points.pps", renamed.as_str());
    client.open("canvas.pps");
    assert_eq!(client.diagnostics("points.pps"), Vec::default());
    assert_eq!(client.diagnostics("canvas.pps"), Vec::default());
    let published: PublishDiagnosticsParams = client.published("shapes.pps").expect("diagnostics");
    assert_eq!(published.version, None);
    let shapes: String = client.text("shapes.pps");
    let expected: Found = error(
        "points.Point",
        "L_UNRESOLVED_IMPORT",
        "unresolved import `points.Point`",
    );
    assert_eq!(found(shapes.as_str(), &published.diagnostics), [expected]);

    // they are published again only when they change, and a fixed error empties them
    client.change("points.pps", renamed.replace("x: u8;", "x: u16;").as_str());
    assert_eq!(client.diagnostics("points.pps"), Vec::default());
    assert_eq!(client.published("shapes.pps"), None);
    client.change("points.pps", valid.as_str());
    let published: PublishDiagnosticsParams = client.published("shapes.pps").expect("diagnostics");
    assert_eq!((published.version, published.diagnostics.len()), (None, 0));
}

#[test]
fn closed_file() {
    // a closed file is the text of its file again, so its diagnostics are emptied
    let mut client: LspClient = LspClient::start();
    let text: String = client.text("points.pps").replace("x: u8;", "x: u9;");
    client.open_with("points.pps", text.as_str());
    assert_eq!(codes(&client.diagnostics("points.pps")), ["V_UNKNOWN_TYPE"]);
    client.close("points.pps");
    let published: PublishDiagnosticsParams = client.published("points.pps").expect("diagnostics");
    assert_eq!((published.version, published.diagnostics.len()), (None, 0));

    // the files that are still open are checked with it
    let renamed: String = client
        .text("points.pps")
        .replace("struct Point {", "struct Spot {");
    client.open_with("points.pps", renamed.as_str());
    client.open("shapes.pps");
    assert_eq!(
        codes(&client.diagnostics("shapes.pps")),
        ["L_UNRESOLVED_IMPORT"]
    );
    client.close("points.pps");
    assert_eq!(client.diagnostics("shapes.pps"), Vec::default());
}

#[test]
fn deprecated_type() {
    // each use of a deprecated type has a warning, and each other name of it a hint, which an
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
    let expected: Vec<Found> = vec![
        (
            "points.Point".to_string(),
            String::default(),
            DiagnosticSeverity::HINT,
            deprecated.clone(),
            hint.to_string(),
        ),
        (
            "Point".to_string(),
            "W_DEPRECATED".to_string(),
            DiagnosticSeverity::WARNING,
            deprecated.clone(),
            "`Shape.center` uses the deprecated type `points.Point`".to_string(),
        ),
        (
            "points.Point".to_string(),
            String::default(),
            DiagnosticSeverity::HINT,
            deprecated.clone(),
            hint.to_string(),
        ),
    ];
    assert_eq!(found(shapes.as_str(), &diagnostics), expected);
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
    let expected: Vec<Found> = vec![(
        "points.Point".to_string(),
        "W_UNUSED_IMPORT".to_string(),
        DiagnosticSeverity::WARNING,
        vec![DiagnosticTag::UNNECESSARY],
        "unused import `points.Point`".to_string(),
    )];
    assert_eq!(found(shapes.as_str(), &diagnostics), expected);
}

#[test]
fn burst_of_changes() {
    // the server checks once the client is idle, so a burst of changes is checked once
    let mut client: LspClient = LspClient::start();
    client.open("points.pps");
    assert_eq!(client.diagnostics("points.pps"), Vec::default());
    let text: String = client.text("points.pps");
    for size in ["u7", "u9", "u10"] {
        let changed: String = text.replace("x: u8;", format!("x: {size};").as_str());
        client.change("points.pps", changed.as_str());
    }
    let published: PublishDiagnosticsParams = client.idle_diagnostics("points.pps");
    assert_eq!(published.version, Some(4));
    assert_eq!(codes(&published.diagnostics), ["V_UNKNOWN_TYPE"]);
}
