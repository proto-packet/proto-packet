use lsp_types::request::HoverRequest;
use lsp_types::{Hover, HoverContents, HoverParams, MarkupKind};
use proto_packet_test_lsp::{LspClient, range_text};

/// Gets the text of the hover of the name at the `needle` in the `file`.
///
/// # Panics
/// Panics if the range of the hover isn't the `name`.
fn hover_of(client: &mut LspClient, file: &str, needle: &str, name: &str) -> Option<String> {
    let params: HoverParams = HoverParams {
        text_document_position_params: client.at(file, needle, 1),
        work_done_progress_params: Default::default(),
    };
    let hover: Hover = client.request::<HoverRequest>(params)?;
    let text: String = client.text(file);
    let range: lsp_types::Range = hover.range.expect("a range");
    assert_eq!(range_text(text.as_str(), range), name, "needle: {needle:?}");
    match hover.contents {
        HoverContents::Markup(markup) => {
            assert_eq!(markup.kind, MarkupKind::Markdown);
            Some(markup.value)
        }
        contents => panic!("expected markup: {contents:?}"),
    }
}

/// Gets the text of the hover of the name at the `needle` in the `file`.
///
/// The name is the first word of the `needle`.
fn hover(client: &mut LspClient, file: &str, needle: &str) -> Option<String> {
    let name: &str = needle
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or(needle);
    hover_of(client, file, needle, name)
}

#[test]
fn declarations() {
    let mut client: LspClient = LspClient::start();
    client.open("shapes.pps");
    let point: String = hover(&mut client, "shapes.pps", "Point = 1").expect("a hover");
    let expected: &str = "```pps
// A point.
struct Point {

    // The x coordinate.
    x: u8;

    // The y coordinate.
    y: u8;
}
```";
    assert_eq!(point.split("\n\n|").next(), Some(expected));

    // a qualified name is the range of its hover
    let qualified: Option<String> = hover_of(
        &mut client,
        "shapes.pps",
        "points.Point = 3",
        "points.Point",
    );
    assert_eq!(qualified, Some(point));
    let color: String = hover(&mut client, "shapes.pps", "Shade = 2").expect("a hover");
    let expected: &str = "```pps
// A color.
enum Color {
    reserved 3, Blue;

    // Red.
    Red = 1;

    // Green.
    Green = 2;
}
```";
    assert_eq!(color, expected);
    assert_eq!(hover(&mut client, "shapes.pps", "u8 = 1"), None);
}

#[test]
fn formatted_declaration() {
    // the declaration is as its file has it once formatted, with its trailing comments
    let mut client: LspClient = LspClient::start();
    let text: &str = "// A point.\ndeprecated   struct Point{x :u8; // the x\n\n\n  y: u8;}\n";
    client.open_with("points.pps", text);
    let point: String = hover(&mut client, "points.pps", "Point{").expect("a hover");
    let expected: &str = "```pps
// A point.
deprecated struct Point {
    x: u8; // the x

    y: u8;
}
```";
    assert_eq!(point.split("\n\n|").next(), Some(expected));
}

#[test]
fn not_parsed() {
    // a declaration in a file that can't be parsed is its keyword & its name
    let mut client: LspClient = LspClient::start();
    client.open_with("points.pps", "// A point.\nstruct Point {\n    x: u8\n}\n");
    let point: Option<String> = hover(&mut client, "points.pps", "Point {");
    assert_eq!(point.as_deref(), Some("```pps\nstruct Point\n```"));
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
