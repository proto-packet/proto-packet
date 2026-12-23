use crate::java::format::{Break, Doc, Fill, Indent, Level};

/// Builds the docs of Java code, by opening and closing levels around them.
pub(crate) struct DocBuilder {
    /// The open levels, with the outermost first.
    levels: Vec<(Indent, Vec<Doc>)>,

    /// The count of the tags.
    tags: usize,
}

impl Default for DocBuilder {
    fn default() -> Self {
        Self {
            levels: vec![(Indent::Fixed(0), Vec::default())],
            tags: 0,
        }
    }
}

impl DocBuilder {
    //! Constants

    /// The indent of a block.
    pub(crate) const BLOCK: usize = 4;

    /// The indent of a continued line.
    pub(crate) const CONTINUED: usize = 8;
}

impl DocBuilder {
    //! Levels

    /// Opens a level with the `indent`.
    pub(crate) fn open(&mut self, indent: Indent) {
        self.levels.push((indent, Vec::default()));
    }

    /// Opens a level with the fixed `indent`.
    pub(crate) fn open_fixed(&mut self, indent: usize) {
        self.open(Indent::Fixed(indent));
    }

    /// Closes the innermost level.
    pub(crate) fn close(&mut self) {
        debug_assert!(self.levels.len() > 1);
        if let Some((indent, docs)) = self.levels.pop() {
            let width: usize = Doc::width_of(&docs);
            self.push(Doc::Level(Level {
                indent,
                docs,
                width,
            }));
        }
    }

    /// Finishes the docs. Returns the docs and the count of the tags.
    pub(crate) fn finish(mut self) -> (Vec<Doc>, usize) {
        debug_assert_eq!(self.levels.len(), 1);
        let docs: Vec<Doc> = self.levels.pop().map(|(_, docs)| docs).unwrap_or_default();
        (docs, self.tags)
    }
}

impl DocBuilder {
    //! Docs

    /// Adds the token with the `text`.
    pub(crate) fn token<S>(&mut self, text: S)
    where
        S: Into<String>,
    {
        self.push(Doc::Token(text.into()));
    }

    /// Adds a space.
    pub(crate) fn space(&mut self) {
        self.push(Doc::Space);
    }

    /// Adds a break with the `fill`, the `flat` text and the `indent`.
    pub(crate) fn brk(&mut self, fill: Fill, flat: &'static str, indent: Indent) {
        self.push(Doc::Break(Break {
            fill,
            flat,
            indent,
            tag: None,
        }));
    }

    /// Adds a break with the `fill` and the `flat` text that records if it was taken in the `tag`.
    pub(crate) fn tagged_brk(&mut self, fill: Fill, flat: &'static str, tag: usize) {
        self.push(Doc::Break(Break {
            fill,
            flat,
            indent: Indent::Fixed(0),
            tag: Some(tag),
        }));
    }

    /// Adds a unified break with the `flat` text.
    pub(crate) fn unified(&mut self, flat: &'static str) {
        self.brk(Fill::Unified, flat, Indent::Fixed(0));
    }

    /// Adds an independent break with the `flat` text.
    pub(crate) fn independent(&mut self, flat: &'static str) {
        self.brk(Fill::Independent, flat, Indent::Fixed(0));
    }

    /// Creates a tag that records if a break was taken.
    pub(crate) fn tag(&mut self) -> usize {
        self.tags += 1;
        self.tags - 1
    }

    /// Adds the `doc` to the innermost level.
    fn push(&mut self, doc: Doc) {
        if let Some((_, docs)) = self.levels.last_mut() {
            docs.push(doc);
        }
    }
}
