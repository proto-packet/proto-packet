/// The code of a script file, written line by line.
///
/// # Note
/// - The code is formatted like Prettier formats it, with an indent of 2 spaces.
/// - A list that doesn't fit on its line is written with one item on each line.
#[must_use]
#[derive(Clone, Debug, Default)]
pub(crate) struct ScriptCode {
    code: String,
    level: usize,
}

impl ScriptCode {
    //! Constants

    /// The most characters on a line, with its indent.
    pub(crate) const WIDTH: usize = 120;

    /// The indent of a level.
    pub(crate) const INDENT: &str = "  ";
}

impl ScriptCode {
    //! Lines

    /// Writes the `line` at the current level.
    pub(crate) fn line<S>(&mut self, line: S)
    where
        S: AsRef<str>,
    {
        let line: &str = line.as_ref();
        if !line.is_empty() {
            for _ in 0..self.level {
                self.code.push_str(Self::INDENT);
            }
            self.code.push_str(line);
        }
        self.code.push('\n');
    }

    /// Writes an empty line.
    pub(crate) fn blank(&mut self) {
        self.code.push('\n');
    }

    /// Writes the `line` that opens a block, and goes a level in.
    pub(crate) fn open<S>(&mut self, line: S)
    where
        S: AsRef<str>,
    {
        self.line(line);
        self.level += 1;
    }

    /// Goes a level out, and writes the `line` that closes a block.
    pub(crate) fn close<S>(&mut self, line: S)
    where
        S: AsRef<str>,
    {
        self.level -= 1;
        self.line(line);
    }

    /// Goes a level in, with no line.
    pub(crate) fn level_in(&mut self) {
        self.level += 1;
    }

    /// Goes a level out, with no line. (ex: after a `case` of a `switch`)
    pub(crate) fn outdent(&mut self) {
        self.level -= 1;
    }

    /// Writes the `line` between two blocks at the outer level. (ex: `} else {`)
    pub(crate) fn reopen<S>(&mut self, line: S)
    where
        S: AsRef<str>,
    {
        self.level -= 1;
        self.line(line);
        self.level += 1;
    }

    /// Writes the `code`, which is already formatted, at the current level.
    pub(crate) fn lines(&mut self, code: &str) {
        for line in code.lines() {
            self.line(line);
        }
    }

    /// Opens the declaration of the `prefix` and the `value`, and gets if it breaks after the
    /// prefix.
    ///
    /// # Note
    /// - The declaration is broken when its first line doesn't fit, so the value is a level in.
    /// - (ex: `export const Name =` and `pp.struct({` on the next line)
    /// - The type of a prefix that doesn't fit is broken instead, like Prettier. (ex: `Name: T = `)
    pub(crate) fn open_declaration(&mut self, prefix: &str, value: &str) -> bool {
        let line: String = format!("{prefix}{value}");
        if self.fits(line.as_str()) {
            self.open(line);
            return false;
        }
        if !self.fits(prefix.trim_end())
            && let Some((head, annotation)) = Self::split_annotation(prefix)
        {
            self.annotated(head, annotation, format!(" = {value}").as_str());
            self.level_in();
            return false;
        }
        self.open(prefix.trim_end());
        self.open(value);
        true
    }

    /// Splits the `prefix` of a declaration into its head and its type. (ex: `export const Name: `
    /// and `T`)
    fn split_annotation(prefix: &str) -> Option<(&str, &str)> {
        let colon: usize = prefix.find(": ")? + 2;
        let annotation: &str = prefix[colon..].strip_suffix(" = ")?;
        Some((&prefix[..colon], annotation))
    }

    /// Closes a declaration with the `line`, which `is_broken` after its prefix.
    pub(crate) fn close_declaration(&mut self, is_broken: bool, line: &str) {
        self.close(line);
        if is_broken {
            self.outdent();
        }
    }

    /// Checks if the `line` fits at the current level.
    #[must_use]
    pub(crate) fn fits(&self, line: &str) -> bool {
        self.level_width() + line.len() <= Self::WIDTH
    }

    /// Gets the width of the indent of the current level.
    #[must_use]
    pub(crate) const fn level_width(&self) -> usize {
        self.level * Self::INDENT.len()
    }
}

impl ScriptCode {
    //! Lists

    /// Writes the `items` between the `open` and the `close` brackets, after the `prefix`.
    ///
    /// # Note
    /// - The items are on one line when it fits, and else each is on its own line with a comma.
    /// - The `suffix` goes after the `close` bracket. (ex: `;`)
    /// - The `pad` is the text inside the brackets on one line. (ex: ` ` for an object)
    pub(crate) fn list(
        &mut self,
        prefix: &str,
        brackets: [&str; 3],
        items: &[String],
        suffix: &str,
    ) {
        let [open, pad, close]: [&str; 3] = brackets;
        let one_line: String = if items.is_empty() {
            format!("{prefix}{open}{close}{suffix}")
        } else {
            format!(
                "{prefix}{open}{pad}{}{pad}{close}{suffix}",
                items.join(", ")
            )
        };
        if self.fits(one_line.as_str()) {
            self.line(one_line);
        } else {
            self.broken_list(prefix, [open, close], items, suffix);
        }
    }

    /// Writes the `items` between the `open` and the `close` brackets, each on its own line.
    fn broken_list(&mut self, prefix: &str, brackets: [&str; 2], items: &[String], suffix: &str) {
        let [open, close]: [&str; 2] = brackets;
        self.open(format!("{prefix}{open}"));
        for item in items {
            self.line(format!("{item},"));
        }
        self.close(format!("{close}{suffix}"));
    }

    /// Writes an object of the `properties`, after the `prefix` and before the `suffix`.
    pub(crate) fn object(&mut self, prefix: &str, properties: &[String], suffix: &str) {
        self.list(prefix, ["{", " ", "}"], properties, suffix);
    }

    /// Writes an array of the `items`, after the `prefix` and before the `suffix`.
    pub(crate) fn array(&mut self, prefix: &str, items: &[String], suffix: &str) {
        self.list(prefix, ["[", "", "]"], items, suffix);
    }
}

impl From<ScriptCode> for String {
    fn from(code: ScriptCode) -> Self {
        code.code
    }
}
