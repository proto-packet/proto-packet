use lsp_types::request::HoverRequest;
use lsp_types::{Hover, HoverContents, HoverParams};
use proto_packet_test_lsp::LspClient;

/// Gets the text of the hover of the name at the `needle` in the `file`.
fn hover(client: &mut LspClient, file: &str, needle: &str) -> Option<String> {
    let params: HoverParams = HoverParams {
        text_document_position_params: client.at(file, needle, 1),
        work_done_progress_params: Default::default(),
    };
    let hover: Hover = client.request::<HoverRequest>(params)?;
    match hover.contents {
        HoverContents::Markup(markup) => Some(markup.value),
        contents => panic!("expected markup: {contents:?}"),
    }
}

#[test]
fn declarations() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let point: String = hover(&mut client, "shapes.pps", "Point = 1").expect("a hover");
    assert!(point.starts_with("```pps\n"), "{point}");
    assert!(point.contains("// A point."), "{point}");
    assert!(point.contains("struct Point {"), "{point}");
    let color: String = hover(&mut client, "shapes.pps", "Shade = 2").expect("a hover");
    assert!(color.contains("enum Color {"), "{color}");
    assert!(
        color.contains("    reserved 3;\n    reserved Blue;\n"),
        "{color}"
    );
    assert_eq!(hover(&mut client, "shapes.pps", "u8 = 1"), None);
}

#[test]
fn fixed_size_struct_layout() {
    // a struct has the offset & the size of each field, & its size
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let point: String = hover(&mut client, "shapes.pps", "Point = 1").expect("a hover");
    let table: &str = point.split("```").last().expect("the layout");
    assert_eq!(
        table.trim(),
        "| Field | Offset | Size |\n| --- | --- | --- |\n| `x` | 0 | 1 |\n| `y` | 1 | 1 |\n\n**Size:** 2 bytes"
    );
}

#[test]
fn variable_size_struct_layout() {
    // bits, presence bits & the entries of the tail
    let mut client: LspClient = LspClient::start();
    let text: &str = "struct Point {\n    x: u32;\n    flag: bool;\n    label: option<string>;\n    name: string;\n    count: option<u16>;\n}\n";
    client.open_with("points.pps", text);
    let point: String = hover(&mut client, "points.pps", "Point {").expect("a hover");
    let table: &str = point.split("```").last().expect("the layout");
    let expected: &str = "| Field | Offset | Size | Presence |
| --- | --- | --- | --- |
| `x` | 0 | 4 |  |
| `flag` | 6, bit 0 | 1 bit |  |
| `label` | tail entry 0 | variable | 6, bit 1 |
| `name` | tail entry 1 | variable |  |
| `count` | 4 | 2 | 6, bit 2 |

**Header:** 11 bytes, with 3 bits at 6 & the end list at 7, then 2 variable-size fields";
    assert_eq!(table.trim(), expected);
}

#[test]
fn no_layout() {
    // only a struct has a layout
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let color: String = hover(&mut client, "shapes.pps", "Shade = 2").expect("a hover");
    assert!(!color.contains("| Field"), "{color}");
}
