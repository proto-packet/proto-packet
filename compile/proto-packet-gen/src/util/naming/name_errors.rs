use crate::{GenError, Language};
use proto_packet_tree::{CallNameRef, CaseNameRef, FieldNameRef, ModPath, TypeNameRef};
use std::collections::BTreeMap;

/// The errors of the names a generator makes from the names of a schema file.
///
/// # Note
/// - A generator gives each name it makes with the type or the member that makes it.
/// - Two types or members that make the same name conflict.
/// - An error has the names in the schema of the two types or members.
#[must_use]
#[derive(Copy, Clone, Debug)]
pub(crate) struct NameErrors<'a> {
    language: Language,
    mod_path: &'a ModPath,
}

impl<'a> NameErrors<'a> {
    //! Construction

    /// Creates the errors of the `language`, for the schema file with the `mod_path`.
    pub(crate) const fn new(language: Language, mod_path: &'a ModPath) -> Self {
        Self { language, mod_path }
    }
}

impl NameErrors<'_> {
    //! Conflicts

    /// Finds the first name that two of the `names` make. Gets the two makers and the name.
    ///
    /// # Note
    /// - Each of the `names` is a name, with the type or the member that makes it.
    pub(crate) fn find_conflict<M, I>(names: I) -> Option<(M, M, String)>
    where
        M: Copy,
        I: IntoIterator<Item = (M, String)>,
    {
        let mut made: BTreeMap<String, M> = BTreeMap::default();
        for (maker, name) in names {
            if let Some(first) = made.get(&name) {
                return Some((*first, maker, name));
            }
            made.insert(name, maker);
        }
        None
    }

    /// Checks that no two types make the same name.
    ///
    /// # Note
    /// - Each of the `names` is a name, with the name of the type that makes it.
    pub(crate) fn check_types<'t, I>(&self, names: I) -> Result<(), GenError>
    where
        I: IntoIterator<Item = (TypeNameRef<'t>, String)>,
    {
        match Self::find_conflict(names) {
            Some((first, second, name)) => Err(self.type_conflict(first, second, name)),
            None => Ok(()),
        }
    }

    /// Checks that no two types make files with the same name, when case is ignored.
    ///
    /// # Note
    /// - Each of the `files` is the name of a file, with the name of the type that makes it.
    /// - The file systems of macOS and Windows ignore case, so `Foo.cs` and `FOO.cs` are one file.
    /// - The name of an error is in lowercase. (ex: `foo.cs`)
    pub(crate) fn check_type_files<'t, I>(&self, files: I) -> Result<(), GenError>
    where
        I: IntoIterator<Item = (TypeNameRef<'t>, String)>,
    {
        self.check_types(
            files
                .into_iter()
                .map(|(type_name, file): (TypeNameRef<'t>, String)| {
                    (type_name, file.to_ascii_lowercase())
                }),
        )
    }

    /// Checks that no two fields of the type with the `type_name` make the same name.
    ///
    /// # Note
    /// - Each of the `names` is a name, with the name of the field that makes it.
    pub(crate) fn check_fields<'f, I>(
        &self,
        type_name: TypeNameRef<'_>,
        names: I,
    ) -> Result<(), GenError>
    where
        I: IntoIterator<Item = (FieldNameRef<'f>, String)>,
    {
        match Self::find_conflict(names) {
            Some((first, second, name)) => Err(GenError::FieldNameConflict {
                language: self.language,
                mod_path: self.mod_path.clone(),
                type_name: type_name.into_owned(),
                first: first.into_owned(),
                second: second.into_owned(),
                name,
            }),
            None => Ok(()),
        }
    }

    /// Checks that no two cases of the enum or the variant with the `type_name` make the same name.
    ///
    /// # Note
    /// - Each of the `names` is a name, with the name of the case that makes it.
    pub(crate) fn check_cases<'c, I>(
        &self,
        type_name: TypeNameRef<'_>,
        names: I,
    ) -> Result<(), GenError>
    where
        I: IntoIterator<Item = (CaseNameRef<'c>, String)>,
    {
        match Self::find_conflict(names) {
            Some((first, second, name)) => Err(GenError::CaseNameConflict {
                language: self.language,
                mod_path: self.mod_path.clone(),
                type_name: type_name.into_owned(),
                first: first.into_owned(),
                second: second.into_owned(),
                name,
            }),
            None => Ok(()),
        }
    }

    /// Checks that no two calls or sub-services of the service with the `type_name` make the same
    /// name.
    ///
    /// # Note
    /// - Each of the `names` is a name, with the name of the call or the sub-service that makes it.
    pub(crate) fn check_calls<'c, I>(
        &self,
        type_name: TypeNameRef<'_>,
        names: I,
    ) -> Result<(), GenError>
    where
        I: IntoIterator<Item = (CallNameRef<'c>, String)>,
    {
        match Self::find_conflict(names) {
            Some((first, second, name)) => Err(GenError::CallNameConflict {
                language: self.language,
                mod_path: self.mod_path.clone(),
                type_name: type_name.into_owned(),
                first: first.into_owned(),
                second: second.into_owned(),
                name,
            }),
            None => Ok(()),
        }
    }
}

impl NameErrors<'_> {
    //! Errors

    /// Creates the error of the types with the `first` and the `second` name that make the `name`.
    pub(crate) fn type_conflict(
        &self,
        first: TypeNameRef<'_>,
        second: TypeNameRef<'_>,
        name: String,
    ) -> GenError {
        GenError::TypeNameConflict {
            language: self.language,
            mod_path: self.mod_path.clone(),
            first: first.into_owned(),
            second: second.into_owned(),
            name,
        }
    }

    /// Creates the error of the reserved `type_name`.
    pub(crate) fn reserved_type(&self, type_name: TypeNameRef<'_>) -> GenError {
        GenError::ReservedTypeName {
            language: self.language,
            mod_path: self.mod_path.clone(),
            type_name: type_name.into_owned(),
        }
    }

    /// Creates the error of the reserved `case_name` of the type with the `type_name`.
    pub(crate) fn reserved_case(
        &self,
        type_name: TypeNameRef<'_>,
        case_name: CaseNameRef<'_>,
    ) -> GenError {
        GenError::ReservedCaseName {
            language: self.language,
            mod_path: self.mod_path.clone(),
            type_name: type_name.into_owned(),
            case_name: case_name.into_owned(),
        }
    }
}
