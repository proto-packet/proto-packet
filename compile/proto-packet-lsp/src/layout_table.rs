use proto_packet_gen::{FieldLayout, FieldPresence, ProjectLayout, StructLayout};
use proto_packet_tree::{LinkedProject, Struct, StructField, TypeDec, WithFieldName};

/// A table of the layout of a struct, in Markdown.
///
/// It has the place & the size of each field, & the size of the struct.
#[derive(Copy, Clone, Debug)]
pub(crate) struct LayoutTable<'a> {
    project: &'a LinkedProject,
}

impl<'a> LayoutTable<'a> {
    //! Construction

    /// Creates a new [LayoutTable] of the structs of the linked `project`.
    pub(crate) const fn new(project: &'a LinkedProject) -> Self {
        Self { project }
    }
}

impl LayoutTable<'_> {
    //! Markdown

    /// Gets the table of the struct with the `qualified` name, if it is a struct of the project.
    ///
    /// # Note
    /// - A field in the header has its offset & its size.
    /// - A variable-size field has its entry of the tail.
    /// - The presence of an optional field is shown when the struct has one.
    pub(crate) fn markdown(&self, qualified: &str) -> Option<String> {
        let (mod_path, type_name): (&str, &str) = qualified.rsplit_once('.')?;
        let TypeDec::Struct(structure) = self
            .project
            .schema_file_with_mod_path(mod_path)?
            .type_dec_with_name(type_name)?
        else {
            return None;
        };
        let layout: StructLayout = StructLayout::new(&ProjectLayout::new(self.project), structure);
        let mut lines: Vec<String> = self.field_rows(structure, &layout);
        if !lines.is_empty() {
            lines.push(String::default());
        }
        lines.push(self.summary(&layout));
        Some(lines.join("\n"))
    }

    /// Gets the rows of the table of the fields of the `structure` with the `layout`.
    ///
    /// # Note
    /// - A struct without fields has no table.
    fn field_rows(&self, structure: &Struct, layout: &StructLayout) -> Vec<String> {
        if structure.fields().is_empty() {
            return Vec::default();
        }
        let has_presence: bool = layout
            .presences()
            .iter()
            .any(|presence: &FieldPresence| presence.is_optional());
        let mut rows: Vec<String> = vec![
            self.row(["Field", "Offset", "Size", "Presence"], has_presence),
            self.row(["---", "---", "---", "---"], has_presence),
        ];
        let fields = structure
            .fields()
            .iter()
            .zip(layout.fields().iter().zip(layout.presences()));
        for (field, (place, presence)) in fields {
            let field: &StructField = field;
            let name: String = format!("`{}`", field.field_name());
            let (offset, size): (String, String) = self.place_cells(*place);
            let presence: String = self.presence_cell(*presence);
            rows.push(self.row([name.as_str(), &offset, &size, &presence], has_presence));
        }
        rows
    }

    /// Gets the offset & the size cells of a field with the `place`.
    fn place_cells(&self, place: FieldLayout) -> (String, String) {
        match place {
            FieldLayout::Bytes { offset, size } => (offset.to_string(), size.to_string()),
            FieldLayout::Bit { offset, bit } => {
                (format!("{offset}, bit {bit}"), "1 bit".to_string())
            }
            FieldLayout::Tail { index, .. } => {
                (format!("tail entry {index}"), "variable".to_string())
            }
        }
    }

    /// Gets the presence cell of a field with the `presence`.
    fn presence_cell(&self, presence: FieldPresence) -> String {
        match presence {
            FieldPresence::Required => String::default(),
            FieldPresence::Bit { offset, bit } => format!("{offset}, bit {bit}"),
            FieldPresence::Zero => "zeros when absent".to_string(),
            FieldPresence::Empty => "empty when absent".to_string(),
        }
    }

    /// Gets the row of a table with the `cells`, without the last one unless it `has_presence`.
    fn row(&self, cells: [&str; 4], has_presence: bool) -> String {
        let cells: &[&str] = if has_presence { &cells } else { &cells[..3] };
        format!("| {} |", cells.join(" | "))
    }

    /// Gets the line with the size of the struct with the `layout`.
    ///
    /// # Note
    /// - A struct with variable-size fields has the size of its header, which they follow.
    fn summary(&self, layout: &StructLayout) -> String {
        let plural = |count: usize, noun: &str| match count {
            1 => format!("1 {noun}"),
            count => format!("{count} {noun}s"),
        };
        let mut parts: Vec<String> = Vec::default();
        if layout.bit_count() > 0 {
            parts.push(format!(
                "{} at {}",
                plural(layout.bit_count(), "bit"),
                layout.bits_offset()
            ));
        }
        if layout.ends_count() > 0 {
            parts.push(format!("the end list at {}", layout.ends_offset()));
        }
        let parts: String = match parts.is_empty() {
            true => String::default(),
            false => format!(", with {}", parts.join(" & ")),
        };
        if layout.is_fixed_size() {
            format!("**Size:** {} bytes{parts}", layout.size())
        } else {
            format!(
                "**Header:** {} bytes{parts}, then {}",
                layout.size(),
                plural(self.tail_count(layout), "variable-size field")
            )
        }
    }

    /// Gets the number of the fields of the `layout` that are in the tail.
    fn tail_count(&self, layout: &StructLayout) -> usize {
        layout
            .fields()
            .iter()
            .filter(|field: &&FieldLayout| matches!(field, FieldLayout::Tail { .. }))
            .count()
    }
}
