use crate::typescript::ScriptCode;

/// A document of code that Prettier would print, which is broken over lines by its groups.
///
/// # Note
/// - A group is on one line when it fits with the code after it, and else its lines are broken.
/// - The groups are printed like Prettier prints them, from the outside in.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) enum ScriptDoc {
    /// Text that is never broken.
    Text(String),

    /// A line break, or nothing when its group is on one line. (Prettier's `softline`)
    SoftLine,

    /// A line break, or a space when its group is on one line. (Prettier's `line`)
    Line,

    /// Text that is only written when its group is broken. (ex: a trailing comma)
    IfBroken(&'static str),

    /// The docs that are on one line when they fit, and else broken.
    Group(Vec<ScriptDoc>),

    /// The docs, whose lines are a level in when broken.
    Indent(Vec<ScriptDoc>),

    /// The docs, one after another.
    Concat(Vec<ScriptDoc>),
}

/// Whether a group is on one line or broken.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Mode {
    Flat,
    Broken,
}

/// A doc to print, with the level of its lines and the mode of its group.
#[derive(Copy, Clone, Debug)]
struct Command<'a> {
    level: usize,
    mode: Mode,
    doc: &'a ScriptDoc,
}

impl ScriptDoc {
    //! Construction

    /// Creates the text `text`.
    pub(crate) fn text<S>(text: S) -> Self
    where
        S: Into<String>,
    {
        Self::Text(text.into())
    }

    /// Creates the docs between the `open` and the `close` brackets, which are each on a line when
    /// broken.
    ///
    /// # Note
    /// - The docs are separated by commas, and the `trailing` text follows the last when broken.
    pub(crate) fn bracketed(
        open: &str,
        docs: Vec<Self>,
        trailing: &'static str,
        close: &str,
    ) -> Self {
        let mut items: Vec<Self> = vec![Self::SoftLine];
        for (index, doc) in docs.into_iter().enumerate() {
            if index > 0 {
                items.push(Self::text(","));
                items.push(Self::Line);
            }
            items.push(doc);
        }
        Self::Group(vec![
            Self::text(open),
            Self::Indent(items),
            Self::IfBroken(trailing),
            Self::SoftLine,
            Self::text(close),
        ])
    }
}

impl ScriptCode {
    //! Docs

    /// Writes the `doc` at the current level, broken over lines like Prettier.
    pub(crate) fn doc_code(&mut self, doc: &ScriptDoc) {
        let start: usize = self.level_width();
        let mut lines: Vec<String> = Vec::default();
        let mut line: String = String::default();
        let mut commands: Vec<Command> = vec![Command {
            level: 0,
            mode: Mode::Broken,
            doc,
        }];
        while let Some(Command { level, mode, doc }) = commands.pop() {
            match doc {
                ScriptDoc::Text(text) => line.push_str(text),
                ScriptDoc::IfBroken(text) if mode == Mode::Broken => line.push_str(text),
                ScriptDoc::IfBroken(_) => {}
                ScriptDoc::Line | ScriptDoc::SoftLine if mode == Mode::Broken => {
                    lines.push(line.trim_end().to_string());
                    line = Self::INDENT.repeat(level);
                }
                ScriptDoc::Line => line.push(' '),
                ScriptDoc::SoftLine => {}
                ScriptDoc::Group(docs) => {
                    let width: usize = start + line.len();
                    let fits: bool = mode == Mode::Flat || Self::doc_fits(docs, &commands, width);
                    let mode: Mode = if fits { Mode::Flat } else { Mode::Broken };
                    Self::push_docs(&mut commands, level, mode, docs);
                }
                ScriptDoc::Indent(docs) => Self::push_docs(&mut commands, level + 1, mode, docs),
                ScriptDoc::Concat(docs) => Self::push_docs(&mut commands, level, mode, docs),
            }
        }
        lines.push(line);
        for line in lines {
            self.line(line);
        }
    }

    /// Pushes the `docs` to the `commands`, so the first is printed first.
    fn push_docs<'a>(
        commands: &mut Vec<Command<'a>>,
        level: usize,
        mode: Mode,
        docs: &'a [ScriptDoc],
    ) {
        for doc in docs.iter().rev() {
            commands.push(Command { level, mode, doc });
        }
    }

    /// Checks if the `docs` of a group fit on one line from the `width`, with the `rest` after them.
    ///
    /// # Note
    /// - The rest is measured to its first line break, like Prettier measures it.
    fn doc_fits(docs: &[ScriptDoc], rest: &[Command], width: usize) -> bool {
        let mut left: isize = Self::WIDTH as isize - width as isize;
        let mut rest_index: usize = rest.len();
        let mut stack: Vec<(Mode, &ScriptDoc)> = docs
            .iter()
            .rev()
            .map(|doc: &ScriptDoc| (Mode::Flat, doc))
            .collect();
        while left >= 0 {
            let Some((mode, doc)) = stack.pop() else {
                if rest_index == 0 {
                    return true;
                }
                rest_index -= 1;
                stack.push((rest[rest_index].mode, rest[rest_index].doc));
                continue;
            };
            match doc {
                ScriptDoc::Text(text) => left -= text.len() as isize,
                ScriptDoc::IfBroken(text) if mode == Mode::Broken => left -= text.len() as isize,
                ScriptDoc::IfBroken(_) => {}
                ScriptDoc::Line if mode == Mode::Flat => left -= 1,
                ScriptDoc::SoftLine if mode == Mode::Flat => {}
                ScriptDoc::Line | ScriptDoc::SoftLine => return true,
                ScriptDoc::Group(docs) | ScriptDoc::Indent(docs) | ScriptDoc::Concat(docs) => {
                    stack.extend(docs.iter().rev().map(|doc: &ScriptDoc| (mode, doc)));
                }
            }
        }
        false
    }
}
