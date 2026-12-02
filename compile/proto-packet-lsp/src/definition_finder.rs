use crate::{IndexedFile, ProjectIndex, SchemaFileChecker};
use lex::lexer::Span;
use proto_packet_gen::SchemaWriter;
use proto_packet_parse::{ParseError, SchemaFileTree, TypeDecTree};
use proto_packet_tree::SchemaFile;
use proto_packet_validate::SchemaFileValidator;
use std::path::{Path, PathBuf};

/// The declaration of a type that a name in a schema file names.
#[derive(Clone, Debug)]
pub(crate) struct Definition {
    path: PathBuf,
    source: String,
    type_name: Span,
    name: Span,
}

impl Definition {
    //! Properties

    /// Gets the path of the schema file with the declaration.
    pub(crate) fn path(&self) -> &Path {
        self.path.as_path()
    }

    /// Gets the source of the schema file with the declaration.
    pub(crate) fn source(&self) -> &str {
        self.source.as_str()
    }

    /// Gets the span of the name of the declaration, in its source.
    pub(crate) const fn type_name(&self) -> Span {
        self.type_name
    }

    /// Gets the span of the name that names the declaration, in the schema file it is in.
    pub(crate) const fn name(&self) -> Span {
        self.name
    }

    /// Gets the declaration as the schema writes it, with its comments.
    ///
    /// # Note
    /// - A declaration in a schema file that isn't valid is only its keyword & its name.
    pub(crate) fn declaration(&self) -> String {
        let name: &str = self.type_name.text(self.source());
        let (tree, errors): (SchemaFileTree, Vec<ParseError>) =
            SchemaFileTree::parse_source_partial(self.source());
        if errors.is_empty()
            && let Some(written) = self.written(&tree, name)
        {
            return written;
        }
        match tree
            .type_decs
            .iter()
            .find(|type_dec: &&TypeDecTree| type_dec.type_name().text(self.source()) == name)
        {
            Some(type_dec) => format!("{} {name}", type_dec.keyword()),
            None => name.to_string(),
        }
    }

    /// Gets the declaration with the `name` of the parsed `tree`, as the schema writes it.
    ///
    /// There is none when the schema file isn't valid.
    fn written(&self, tree: &SchemaFileTree, name: &str) -> Option<String> {
        let schema_file: SchemaFile =
            SchemaFileValidator::new(self.source(), &SchemaFileChecker::config_mods())
                .validate(tree)
                .ok()?;
        Some(SchemaWriter.text(schema_file.type_dec_with_name(name)?))
    }
}

/// A finder of the declarations of the types the names of schema files name.
#[derive(Copy, Clone, Debug)]
pub(crate) struct DefinitionFinder<'a> {
    index: &'a ProjectIndex,
}

impl<'a> DefinitionFinder<'a> {
    //! Construction

    /// Creates a new [DefinitionFinder] of the types of the project of the `index`.
    pub(crate) const fn new(index: &'a ProjectIndex) -> Self {
        Self { index }
    }
}

impl DefinitionFinder<'_> {
    //! Find

    /// Finds the declaration of the type at the byte `offset` of the schema file at the `path`.
    ///
    /// # Note
    /// - The type is the one a name names, or the one whose name is declared at the offset.
    /// - (see [IndexedFile::target_at])
    /// - A built-in type has no declaration.
    pub(crate) fn find(&self, path: &Path, offset: usize) -> Option<Definition> {
        let (name, qualified): (Span, String) = self.index.file(path)?.target_at(offset)?;
        let (file, type_dec): (&IndexedFile, &TypeDecTree) =
            self.index.declaration(qualified.as_str())?;
        Some(Definition {
            path: file.path().to_path_buf(),
            source: file.source().to_string(),
            type_name: type_dec.type_name(),
            name,
        })
    }
}
