use lsp_types::request::WorkspaceSymbolRequest;
use lsp_types::{
    SymbolInformation, WorkspaceSymbol, WorkspaceSymbolParams, WorkspaceSymbolResponse,
};
use proto_packet_test_lsp::LspClient;

/// Gets the symbols whose names match the `query`, as their names & their containers, in order.
fn symbols(client: &mut LspClient, query: &str) -> Vec<(String, String)> {
    let params: WorkspaceSymbolParams = WorkspaceSymbolParams {
        query: query.to_string(),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    // a nested symbol with a location is read as a flat one, since the JSON is the same
    let mut found: Vec<(String, String)> = match client.request::<WorkspaceSymbolRequest>(params) {
        Some(WorkspaceSymbolResponse::Flat(symbols)) => symbols
            .into_iter()
            .map(|symbol: SymbolInformation| {
                (symbol.name, symbol.container_name.unwrap_or_default())
            })
            .collect(),
        Some(WorkspaceSymbolResponse::Nested(symbols)) => symbols
            .into_iter()
            .map(|symbol: WorkspaceSymbol| (symbol.name, symbol.container_name.unwrap_or_default()))
            .collect(),
        None => panic!("expected workspace symbols"),
    };
    found.sort();
    found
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
        let expected: Vec<(String, String)> = expected
            .iter()
            .map(|(name, container): &(&str, &str)| (name.to_string(), container.to_string()))
            .collect();
        assert_eq!(symbols(&mut client, query), expected, "query: {query:?}");
    }
}

#[test]
fn empty_query() {
    // every type & member of the project
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let found: Vec<(String, String)> = symbols(&mut client, "");
    for name in [
        "Canvas", "draw", "Color", "Green", "Lone", "Point", "x", "Shape", "Thick",
    ] {
        assert!(
            found
                .iter()
                .any(|(found, _): &(String, String)| found == name),
            "expected {name}: {found:?}"
        );
    }
}
