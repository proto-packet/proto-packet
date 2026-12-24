use crate::java::format::{Break, Doc, Fill, Level};

/// Lays out docs in lines, as google-java-format does.
///
/// # Note
/// - The tokens right after a level count toward its width, until the next break or level.
pub(crate) struct DocLayout {
    /// The code so far.
    code: String,

    /// The column of the end of the code.
    column: usize,

    /// Whether the break with each tag was taken.
    tags: Vec<bool>,
}

impl DocLayout {
    //! Constants

    /// The most columns of a line.
    pub(crate) const MAX_WIDTH: usize = 100;
}

impl DocLayout {
    //! Layout

    /// Lays out the `docs` with the `tags` on a line with the `indent`.
    pub(crate) fn lay_out(docs: &[Doc], tags: usize, indent: usize) -> String {
        let mut layout: Self = Self {
            code: " ".repeat(indent),
            column: indent,
            tags: vec![false; tags],
        };
        layout.split(docs, indent, 0);
        layout.code
    }

    /// Lays out the `level` in the level with the `indent`, followed by the `trail` width.
    fn level(&mut self, level: &Level, indent: usize, trail: usize) {
        if self.column + level.width + trail <= Self::MAX_WIDTH {
            self.flat(&level.docs);
        } else {
            let indent: usize = level.indent.past(indent, &self.tags);
            self.broken(&level.docs, indent, trail);
        }
    }

    /// Lays out the `docs` of a level with the `indent` that doesn't fit on one line.
    fn broken(&mut self, docs: &[Doc], indent: usize, trail: usize) {
        let breaks: Vec<usize> = docs
            .iter()
            .enumerate()
            .filter(|(_, doc)| matches!(doc, Doc::Break(_)))
            .map(|(i, _)| i)
            .collect();
        let first_end: usize = breaks.first().copied().unwrap_or(docs.len());
        let first_trail: usize = if breaks.is_empty() { trail } else { 0 };
        let mut must_break: bool = !self.fits(&docs[..first_end], first_trail);
        self.split(&docs[..first_end], indent, first_trail);
        for (n, start) in breaks.iter().enumerate() {
            let end: usize = breaks.get(n + 1).copied().unwrap_or(docs.len());
            let split_trail: usize = if n + 1 == breaks.len() { trail } else { 0 };
            let split: &[Doc] = &docs[start + 1..end];
            if let Doc::Break(brk) = &docs[*start] {
                self.brk(brk, indent, split, split_trail, must_break);
            }
            must_break = !self.fits(split, split_trail);
            self.split(split, indent, split_trail);
        }
    }

    /// Lays out the `brk` of the level with the `indent`, before the `split` and the `trail` width.
    fn brk(&mut self, brk: &Break, indent: usize, split: &[Doc], trail: usize, must_break: bool) {
        let width: usize = brk.flat.len() + Doc::width_of(split) + trail;
        let is_taken: bool =
            brk.fill == Fill::Unified || must_break || self.column + width > Self::MAX_WIDTH;
        if let Some(tag) = brk.tag {
            self.tags[tag] = is_taken;
        }
        if is_taken {
            let column: usize = brk.indent.past(indent, &self.tags);
            self.code.push('\n');
            self.code.push_str(" ".repeat(column).as_str());
            self.column = column;
        } else {
            self.push(brk.flat);
        }
    }

    /// Lays out the `split` of a level with the `indent`, followed by the `trail` width.
    fn split(&mut self, split: &[Doc], indent: usize, trail: usize) {
        for (i, doc) in split.iter().enumerate() {
            match doc {
                Doc::Token(text) => self.push(text),
                Doc::Space => self.push(" "),
                Doc::Break(brk) => self.push(brk.flat),
                Doc::Level(level) => self.level(level, indent, Self::trail(split, i, trail)),
            }
        }
    }

    /// Lays out the `docs` on one line.
    fn flat(&mut self, docs: &[Doc]) {
        for doc in docs {
            match doc {
                Doc::Token(text) => self.push(text),
                Doc::Space => self.push(" "),
                Doc::Break(brk) => self.push(brk.flat),
                Doc::Level(level) => self.flat(&level.docs),
            }
        }
    }
}

impl DocLayout {
    //! Utils

    /// Checks if the `docs` and the `trail` width fit on the line.
    fn fits(&self, docs: &[Doc], trail: usize) -> bool {
        self.column + Doc::width_of(docs) + trail <= Self::MAX_WIDTH
    }

    /// Gets the width of the tokens after the doc at the `index` of the `split`.
    ///
    /// # Note
    /// - The tokens end at a break, or at the end of the split where the `trail` width follows.
    fn trail(split: &[Doc], index: usize, trail: usize) -> usize {
        let mut width: usize = 0;
        for doc in &split[index + 1..] {
            if Self::add_width_to_break(doc, &mut width) {
                return width;
            }
        }
        width + trail
    }

    /// Adds the width of the `doc` before its first break to the `width`, and gets if it has one.
    fn add_width_to_break(doc: &Doc, width: &mut usize) -> bool {
        match doc {
            Doc::Token(_) | Doc::Space => {
                *width += doc.width();
                false
            }
            Doc::Break(_) => true,
            Doc::Level(level) => level
                .docs
                .iter()
                .any(|doc: &Doc| Self::add_width_to_break(doc, width)),
        }
    }

    /// Adds the `text` to the code.
    fn push(&mut self, text: &str) {
        self.code.push_str(text);
        self.column += text.chars().count();
    }
}
