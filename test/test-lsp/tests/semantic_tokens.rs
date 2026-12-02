use lsp_types::request::SemanticTokensFullRequest;
use lsp_types::{
    SemanticTokenModifier, SemanticTokenType, SemanticTokens, SemanticTokensLegend,
    SemanticTokensParams, SemanticTokensResult, SemanticTokensServerCapabilities,
    TextDocumentIdentifier,
};
use proto_packet_test_lsp::LspClient;

/// Gets the tokens of the `file`, as the text, the kind & the modifiers of each.
fn tokens(client: &mut LspClient, file: &str) -> Vec<(String, String, Vec<String>)> {
    let Some(SemanticTokensServerCapabilities::SemanticTokensOptions(options)) =
        client.capabilities().semantic_tokens_provider.clone()
    else {
        panic!("expected semantic tokens");
    };
    let legend: SemanticTokensLegend = options.legend;
    let params: SemanticTokensParams = SemanticTokensParams {
        text_document: TextDocumentIdentifier::new(client.uri(file)),
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    };
    let Some(SemanticTokensResult::Tokens(SemanticTokens { data, .. })) =
        client.request::<SemanticTokensFullRequest>(params)
    else {
        panic!("expected tokens");
    };
    let text: String = client.text(file);
    let lines: Vec<&str> = text.lines().collect();
    let (mut line, mut start): (u32, u32) = (0, 0);
    data.iter()
        .map(|token| {
            if token.delta_line > 0 {
                start = 0;
            }
            line += token.delta_line;
            start += token.delta_start;
            let first: usize = start as usize;
            let name: &str = &lines[line as usize][first..first + token.length as usize];
            let kind: &SemanticTokenType = &legend.token_types[token.token_type as usize];
            let modifiers: Vec<String> = legend
                .token_modifiers
                .iter()
                .enumerate()
                .filter(|(index, _)| token.token_modifiers_bitset & (1 << index) != 0)
                .map(|(_, modifier): (usize, &SemanticTokenModifier)| modifier.as_str().to_string())
                .collect();
            (name.to_string(), kind.as_str().to_string(), modifiers)
        })
        .collect()
}

/// Gets the tokens of the `file` that are names, as the text, the kind & the modifiers of each.
///
/// # Note
/// - The keywords, the comments, the strings & the numbers are left out.
fn name_tokens(client: &mut LspClient, file: &str) -> Vec<(String, String, Vec<String>)> {
    tokens(client, file)
        .into_iter()
        .filter(|(_, kind, _)| !["keyword", "comment", "string", "number"].contains(&kind.as_str()))
        .collect()
}

/// Gets the `expected` tokens as owned strings.
fn owned(expected: &[(&str, &str, &[&str])]) -> Vec<(String, String, Vec<String>)> {
    expected
        .iter()
        .map(|(name, kind, modifiers)| {
            let modifiers: Vec<String> = modifiers.iter().map(|m: &&str| m.to_string()).collect();
            (name.to_string(), kind.to_string(), modifiers)
        })
        .collect()
}

#[test]
fn names() {
    // the types by their kinds, the mod paths, the members & the built-in types
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let expected: &[(&str, &str, &[&str])] = &[
        ("colors", "namespace", &[]),
        ("Color", "enum", &[]),
        ("Shade", "enum", &["declaration"]),
        ("points", "namespace", &[]),
        ("Point", "struct", &[]),
        ("Shape", "class", &["declaration"]),
        ("center", "property", &["declaration"]),
        ("Point", "struct", &[]),
        ("color", "property", &["declaration"]),
        ("Shade", "enum", &[]),
        ("corner", "property", &["declaration"]),
        ("points", "namespace", &[]),
        ("Point", "struct", &[]),
        ("Outline", "enum", &["declaration"]),
        ("Thin", "enumMember", &["declaration"]),
        ("u8", "type", &["defaultLibrary"]),
        ("Thick", "enumMember", &["declaration"]),
        ("u16", "type", &["defaultLibrary"]),
    ];
    assert_eq!(name_tokens(&mut client, "shapes.pps"), owned(expected));
}

#[test]
fn calls_and_reserved_names() {
    let mut client: LspClient = LspClient::start();
    client.open("canvas.pps");
    let expected: &[(&str, &str, &[&str])] = &[
        ("shapes", "namespace", &[]),
        ("Shape", "class", &[]),
        ("Canvas", "interface", &["declaration"]),
        ("draw", "method", &["declaration"]),
        ("Shape", "class", &[]),
        ("u8", "type", &["defaultLibrary"]),
    ];
    assert_eq!(name_tokens(&mut client, "canvas.pps"), owned(expected));
    client.open("colors.pps");
    let colors: Vec<(String, String, Vec<String>)> = name_tokens(&mut client, "colors.pps");
    assert_eq!(colors[1], owned(&[("Blue", "enumMember", &[])])[0]);
}

#[test]
fn deprecated() {
    // a deprecated type is deprecated where it is declared & where it is named
    let mut client: LspClient = LspClient::start();
    let points: String = client
        .text("points.pps")
        .replace("struct Point {\n", "deprecated struct Point {\n");
    client.open_with("points.pps", points.as_str());
    client.open("shapes.pps");
    let declared: Vec<(String, String, Vec<String>)> = name_tokens(&mut client, "points.pps");
    assert_eq!(
        declared[0],
        owned(&[("Point", "struct", &["declaration", "deprecated"])])[0]
    );
    let named: Vec<(String, String, Vec<String>)> = name_tokens(&mut client, "shapes.pps");
    assert_eq!(named[4], owned(&[("Point", "struct", &["deprecated"])])[0]);
}

#[test]
fn keywords_comments_strings_numbers() {
    // the keywords are tokens, so an editor needs no grammar of them, & a name like a keyword isn't
    let mut client: LspClient = LspClient::start();
    let text: &str = "// A shape.\ndeprecated message Shape {\n    config rust.name = \"Form\";\n    reserved 4 to 6;\n\n    config: box option<map<u8, set<[2]u8>>> = 1 {\n        config rust.skip = true;\n    };\n}\n";
    client.open_with("shapes.pps", text);
    let expected: &[(&str, &str, &[&str])] = &[
        ("// A shape.", "comment", &[]),
        ("deprecated", "keyword", &[]),
        ("message", "keyword", &[]),
        ("Shape", "class", &["declaration", "deprecated"]),
        ("config", "keyword", &[]),
        ("rust.name", "decorator", &[]),
        ("\"Form\"", "string", &[]),
        ("reserved", "keyword", &[]),
        ("4", "number", &[]),
        ("to", "keyword", &[]),
        ("6", "number", &[]),
        ("config", "property", &["declaration"]),
        ("box", "keyword", &[]),
        ("option", "keyword", &[]),
        ("map", "keyword", &[]),
        ("u8", "type", &["defaultLibrary"]),
        ("set", "keyword", &[]),
        ("2", "number", &[]),
        ("u8", "type", &["defaultLibrary"]),
        ("1", "number", &[]),
        ("config", "keyword", &[]),
        ("rust.skip", "decorator", &[]),
        ("true", "keyword", &[]),
    ];
    assert_eq!(tokens(&mut client, "shapes.pps"), owned(expected));
}
