use lsp_types::request::WorkspaceSymbolRequest;
use lsp_types::{
    Location, OneOf, SymbolInformation, WorkspaceSymbol, WorkspaceSymbolParams,
    WorkspaceSymbolResponse,
};
use proto_packet_test_lsp::{LspClient, range_text};

/// Gets the symbols whose names match the `query`, as their names and their containers, in order.
///
/// # Panics
/// Panics if the location of a symbol isn't its name in its file.
fn symbols(client: &mut LspClient, query: &str) -> Vec<(String, String)> {
    let params: WorkspaceSymbolParams = WorkspaceSymbolParams {
        query: query.to_string(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    // a nested symbol with a location is read as a flat one, since the JSON is the same
    let found: Vec<(String, String, Location)> =
        match client.request::<WorkspaceSymbolRequest>(params) {
            Some(WorkspaceSymbolResponse::Flat(symbols)) => symbols
                .into_iter()
                .map(|symbol: SymbolInformation| {
                    let container: String = symbol.container_name.unwrap_or_default();
                    (symbol.name, container, symbol.location)
                })
                .collect(),
            Some(WorkspaceSymbolResponse::Nested(symbols)) => symbols
                .into_iter()
                .map(|symbol: WorkspaceSymbol| {
                    let OneOf::Left(location) = symbol.location else {
                        panic!("expected a location: {}", symbol.name);
                    };
                    let container: String = symbol.container_name.unwrap_or_default();
                    (symbol.name, container, location)
                })
                .collect(),
            None => panic!("expected workspace symbols"),
        };
    let mut symbols: Vec<(String, String)> = Vec::default();
    for (name, container, location) in found {
        let text: String = client.text(client.file_of(&location.uri).as_str());
        assert_eq!(range_text(text.as_str(), location.range), name);
        symbols.push((name, container));
    }
    symbols.sort();
    symbols
}

/// Gets the `symbols` as owned strings.
fn owned(symbols: &[(&str, &str)]) -> Vec<(String, String)> {
    symbols
        .iter()
        .map(|(name, container): &(&str, &str)| (name.to_string(), container.to_string()))
        .collect()
}

#[test]
fn queries() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let test_cases: &[(&str, &[(&str, &str)])] = &[
        ("pt", &[("Point", "points")]),
        ("RED", &[("Red", "colors.Color")]),
        ("lone", &[("Lone", "extra.lone")]),
        ("crn", &[("corner", "shapes.Shape")]),
        ("zzz", &[]),
    ];
    for (query, expected) in test_cases {
        assert_eq!(
            symbols(&mut client, query),
            owned(expected),
            "query: {query:?}"
        );
    }
}

#[test]
fn empty_query() {
    // every type and member of the project
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let expected: &[(&str, &str)] = &[
        ("Canvas", "canvas"),
        ("Color", "colors"),
        ("Green", "colors.Color"),
        ("Lone", "extra.lone"),
        ("Outline", "shapes"),
        ("Point", "points"),
        ("Red", "colors.Color"),
        ("Shape", "shapes"),
        ("Thick", "shapes.Outline"),
        ("Thin", "shapes.Outline"),
        ("center", "shapes.Shape"),
        ("color", "shapes.Shape"),
        ("corner", "shapes.Shape"),
        ("draw", "canvas.Canvas"),
        ("x", "points.Point"),
        ("y", "points.Point"),
    ];
    assert_eq!(symbols(&mut client, ""), owned(expected));
}
