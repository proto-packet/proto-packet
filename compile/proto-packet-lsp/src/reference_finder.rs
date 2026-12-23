use crate::{IndexedFile, ProjectIndex};
use lex::lexer::Span;
use proto_packet_parse::{ImportTree, NameTree, TypeDecTree};
use proto_packet_tree::TypeName;

/// A place in a schema file that declares a type or names it.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Reference<'a> {
    file: &'a IndexedFile,
    span: Span,
    rename: Option<Span>,
    is_declaration: bool,
}

impl<'a> Reference<'a> {
    //! Properties

    /// Gets the schema file.
    pub(crate) const fn file(&self) -> &'a IndexedFile {
        self.file
    }

    /// Gets the span of the name.
    pub(crate) const fn span(&self) -> Span {
        self.span
    }

    /// Gets the span of the part of the name that a rename of the type replaces, which is its last
    /// name.
    ///
    /// A name that is an alias of an import has none, since the alias stays.
    pub(crate) const fn rename(&self) -> Option<Span> {
        self.rename
    }

    /// Checks if the reference is the declaration of the type.
    pub(crate) const fn is_declaration(&self) -> bool {
        self.is_declaration
    }
}

/// A finder of the places in the schema files of a project that declare or name a type.
#[derive(Copy, Clone, Debug)]
pub(crate) struct ReferenceFinder<'a> {
    index: &'a ProjectIndex,
}

impl<'a> ReferenceFinder<'a> {
    //! Construction

    /// Creates a new [ReferenceFinder] of the types of the project of the `index`.
    pub(crate) const fn new(index: &'a ProjectIndex) -> Self {
        Self { index }
    }
}

impl<'a> ReferenceFinder<'a> {
    //! Find

    /// Finds the declaration of the type with the `qualified` name, and each name that names it.
    ///
    /// # Note
    /// - The declaration is first, and a type without one in the project has only its names.
    /// - A type of a dependency has its declaration there, and its names in the project.
    pub(crate) fn find(&self, qualified: &str) -> Vec<Reference<'a>> {
        let mut references: Vec<Reference<'a>> = Vec::default();
        if let Some((file, type_dec)) = self.index.declaration(qualified) {
            references.push(Reference {
                file,
                span: type_dec.type_name(),
                rename: Some(type_dec.type_name()),
                is_declaration: true,
            });
        }
        for file in self.index.files() {
            for name in file.names() {
                if file.resolve(name).as_deref() == Some(qualified) {
                    references.push(Reference {
                        file,
                        span: name.span(),
                        rename: self.rename_span(file, name),
                        is_declaration: false,
                    });
                }
            }
        }
        references
    }

    /// Gets the span of the part of the `name` in the `file` that a rename of its type replaces.
    fn rename_span(&self, file: &IndexedFile, name: &NameTree) -> Option<Span> {
        let last: Span = *name.idents().last()?;
        if name.idents().len() > 1 {
            return Some(last);
        }
        let local: &str = last.text(file.source());
        if file.type_dec(local).is_some() {
            return Some(last);
        }
        match file.import_of(local) {
            Some(ImportTree { alias: Some(_), .. }) => None,
            _ => Some(last),
        }
    }
}

impl<'a> ReferenceFinder<'a> {
    //! Rename

    /// Finds the references a rename of the type with the `qualified` name to `new_name` changes.
    ///
    /// # Errors
    /// Returns the message of why the type can't be renamed.
    /// - The type has no declaration in the project.
    /// - The `new_name` isn't a type name.
    /// - A file names the type without an alias, and already names another type the `new_name`.
    pub(crate) fn rename(
        &self,
        qualified: &str,
        new_name: &str,
    ) -> Result<Vec<Reference<'a>>, String> {
        TypeName::new(new_name).map_err(|error| error.to_string())?;
        let (declared, _): (&IndexedFile, &TypeDecTree) = self
            .index
            .declaration(qualified)
            .ok_or_else(|| format!("the type `{qualified}` isn't declared in the project"))?;
        let references: Vec<Reference<'a>> = self
            .find(qualified)
            .into_iter()
            .filter(|reference: &Reference<'a>| reference.rename.is_some())
            .collect();
        for reference in &references {
            let file: &IndexedFile = reference.file;
            let is_local: bool = std::ptr::eq(file, declared)
                || file.tree().imports.iter().any(|import: &ImportTree| {
                    import.alias.is_none() && import.name.span() == reference.span
                });
            if is_local && file.is_local_name(new_name) {
                return Err(format!(
                    "`{new_name}` already names a type in `{}`",
                    file.path().display()
                ));
            }
        }
        Ok(references)
    }
}
