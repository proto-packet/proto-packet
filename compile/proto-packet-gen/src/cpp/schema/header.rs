use crate::GeneratedFile;
use code_gen::cpp::{Include, Namespace};
use code_gen::{Block, CodeBuffer, EmptyLine, Statement, WithStatements};

/// The code of a generated header.
#[must_use]
#[derive(Default)]
pub(crate) struct Header {
    blocks: Vec<Block>,
    namespaces: Vec<Namespace>,
    uses_deprecated: bool,
}

impl Header {
    //! Builder

    /// Sets if the code `uses_deprecated` elements. Returns the header itself.
    ///
    /// # Note
    /// - The code after the includes is then without the warnings of their uses.
    /// - The code that uses the header is still warned.
    /// - The macros of the runtime turn the warnings off and on, for each compiler.
    pub(crate) fn with_deprecated_uses(mut self, uses_deprecated: bool) -> Self {
        self.uses_deprecated = uses_deprecated;
        self
    }

    /// Adds a block of `includes`, which are sorted. Returns the header itself.
    ///
    /// # Note
    /// - An include is quoted when it is relative to the header. (ex: `../point.hpp`)
    pub(crate) fn with_includes(mut self, mut includes: Vec<String>, is_quoted: bool) -> Self {
        if includes.is_empty() {
            return self;
        }
        includes.sort();
        includes.dedup();
        let mut block: Block = Block::default();
        for include in includes {
            block.add_statement(Include::from(include).with_quoted(is_quoted));
        }
        self.blocks.push(block);
        self
    }

    /// Adds the `namespace` with the `code`, if there is code. Returns the header itself.
    pub(crate) fn with_namespace(mut self, namespace: &str, code: Block) -> Self {
        if !code.statements().is_empty() {
            let mut namespace: Namespace = Namespace::from(namespace);
            namespace.add_statement(code);
            self.namespaces.push(namespace);
        }
        self
    }
}

impl Header {
    //! Code

    /// Gets the generated header with the `path`.
    pub(crate) fn file(&self, path: std::path::PathBuf) -> GeneratedFile {
        let mut b: CodeBuffer = CodeBuffer::default();
        b.write(GeneratedFile::marker_line("//").as_str());
        b.end_line();
        b.end_line();
        b.write("#pragma once");
        b.end_line();
        for block in &self.blocks {
            b.end_line();
            block.write(&mut b, 0);
        }
        if self.uses_deprecated {
            b.end_line();
            b.line(0, "PROTO_PACKET_ALLOW_DEPRECATED_BEGIN");
        }
        for namespace in &self.namespaces {
            EmptyLine::default().write(&mut b, 0);
            namespace.write(&mut b, 0);
        }
        if self.uses_deprecated {
            b.end_line();
            b.line(0, "PROTO_PACKET_ALLOW_DEPRECATED_END");
        }
        GeneratedFile::new(path, b.into())
    }
}
