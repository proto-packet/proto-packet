use crate::{CodecError, Place};
use proto_packet::io::MAX_NESTED_LEVELS;
use proto_packet_gen::{ProjectLayout, TypeLayout};
use proto_packet_tree::{GeneralType, IntegerType, LinkedProject, QualifiedName, TypeDec, TypeTag};

/// A codec of the values of a project, by its schema and without generated code.
///
/// # Note
/// - The JSON of a value is the JSON of the generated code, in every language.
/// - The types of the dependencies of the project can be decoded and encoded too.
#[must_use]
#[derive(Clone, Debug)]
pub struct Codec<'a> {
    project: &'a LinkedProject,
    layout: ProjectLayout,
}

impl<'a> Codec<'a> {
    //! Construction

    /// Creates the [Codec].
    pub fn new(project: &'a LinkedProject) -> Self {
        Self {
            project,
            layout: ProjectLayout::new(project),
        }
    }
}

impl Codec<'_> {
    //! Decode

    /// Decodes the `bytes` of a value of the `type_tag` to its JSON.
    ///
    /// # Errors
    /// Returns an error if the `bytes` aren't a valid encoding of the type.
    pub fn decode(&self, type_tag: &TypeTag, bytes: &[u8]) -> Result<String, CodecError> {
        let mut json: String = String::default();
        self.write_json(Place::Whole, type_tag, bytes, MAX_NESTED_LEVELS, &mut json)?;
        Ok(json)
    }
}

impl Codec<'_> {
    //! Encode

    /// Encodes the `json` of a value of the `type_tag` to its bytes.
    ///
    /// # Errors
    /// Returns an error if the `json` isn't a value of the type.
    pub fn encode(&self, type_tag: &TypeTag, json: &str) -> Result<Vec<u8>, CodecError> {
        self.read_json(type_tag, json, MAX_NESTED_LEVELS)
    }
}

impl Codec<'_> {
    //! Types

    /// Gets the project.
    pub(crate) fn project(&self) -> &LinkedProject {
        self.project
    }

    /// Gets the layout of the project.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the declaration of the type with the `name`.
    ///
    /// # Errors
    /// Returns the message of the error if the project has no type with the `name`.
    pub(crate) fn type_dec(&self, name: &QualifiedName) -> Result<&TypeDec, String> {
        match self.project.type_dec_with_name(name.to_ref()) {
            Some(TypeDec::Service(_)) => Err(format!("a service has no values, found `{name}`")),
            Some(type_dec) => Ok(type_dec),
            None => Err(format!("unknown type `{name}`")),
        }
    }

    /// Gets the size of every value of the `type_tag`, or `None` for a variable-size type.
    pub(crate) fn size(&self, type_tag: &TypeTag) -> Option<usize> {
        TypeLayout::value_size_u64(&self.layout, type_tag)
            .map(|size: u64| usize::try_from(size).unwrap_or(usize::MAX))
    }

    /// Checks if an element of the `type_tag` is one bit of its list, which only a `bool` is.
    pub(crate) fn is_bit(&self, type_tag: &TypeTag) -> bool {
        *type_tag == TypeTag::General(GeneralType::Boolean)
    }

    /// Checks if a list of the `type_tag` is base-64 text in JSON, which only a list of `u8` is.
    pub(crate) fn is_byte(&self, type_tag: &TypeTag) -> bool {
        *type_tag == TypeTag::Integer(IntegerType::UnsignedInt8)
    }
}
