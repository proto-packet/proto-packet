use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason, edit_distance};
use custom_string::ValidationError;
use lex::lexer::Span;
use proto_packet_parse::{NameTree, TypeTagTree};
use proto_packet_tree::{
    FixedType, FloatType, GeneralType, IntegerType, ProbabilityType, QualifiedName, TimeType,
    TypeTag,
};
use std::num::NonZeroU32;

impl SchemaFileValidator<'_> {
    //! Type Tags

    /// Validates a type tag.
    pub fn validate_type_tag(&self, tree: &TypeTagTree) -> Result<TypeTag, ValidateError> {
        match tree {
            TypeTagTree::Name(name) => self.validate_type_name(name),
            TypeTagTree::List { base, .. } => Ok(self.validate_type_tag(base)?.to_list()),
            TypeTagTree::Array { len, base, .. } => {
                let len: NonZeroU32 =
                    self.validate_number(*len, ValidateErrorReason::InvalidArrayLength)?;
                Ok(self.validate_type_tag(base)?.to_array(len))
            }
            TypeTagTree::Set { base, .. } => Ok(self.validate_type_tag(base)?.to_set()),
            TypeTagTree::Map { key, value, .. } => Ok(TypeTag::map(
                self.validate_type_tag(key)?,
                self.validate_type_tag(value)?,
            )),
            TypeTagTree::Option { base, .. } => Ok(self.validate_type_tag(base)?.to_option()),
            TypeTagTree::Fixed {
                precision, scale, ..
            } => self
                .validate_fixed(*precision, *scale)
                .map(TypeTag::from)
                .ok_or_else(|| ValidateError::new(tree.span(), ValidateErrorReason::InvalidFixed)),
        }
    }

    /// Validates the `precision` and the `scale` of a fixed-point decimal type.
    ///
    /// # Note
    /// - A number is only its digits, with no sign and no leading zero, so a scale of 0 is `0`.
    fn validate_fixed(&self, precision: Span, scale: Span) -> Option<FixedType> {
        let precision: u8 = self
            .validate_number(precision, ValidateErrorReason::InvalidFixed)
            .ok()?;
        let scale: u8 = match scale.text(self.source()) {
            "0" => 0,
            _ => self
                .validate_number(scale, ValidateErrorReason::InvalidFixed)
                .ok()?,
        };
        FixedType::new(precision, scale)
    }

    /// Validates the `name` of a type.
    ///
    /// # Note
    /// - A name with a mod path or an uppercase first letter is a named type.
    /// - Any other name is a built-in type.
    fn validate_type_name(&self, name: &NameTree) -> Result<TypeTag, ValidateError> {
        let text: String = name.to_text(self.source());
        let is_named: bool =
            name.idents().len() > 1 || text.starts_with(|first: char| first.is_ascii_uppercase());
        if is_named {
            return QualifiedName::new(text).map(TypeTag::from).map_err(
                |error: ValidationError| ValidateError::invalid_name(name.span(), error.message()),
            );
        }
        match self.built_in_type(text.as_str()) {
            Some(type_tag) => Ok(type_tag),
            None => {
                let suggestion: Option<&'static str> = self.suggest_type_name(text.as_str());
                let reason: ValidateErrorReason = ValidateErrorReason::UnknownType {
                    name: text,
                    suggestion,
                };
                Err(ValidateError::new(name.span(), reason))
            }
        }
    }

    /// Gets the built-in type with the `name`.
    fn built_in_type(&self, name: &str) -> Option<TypeTag> {
        GeneralType::from_name(name)
            .map(TypeTag::from)
            .or_else(|| IntegerType::from_name(name).map(TypeTag::from))
            .or_else(|| FloatType::from_name(name).map(TypeTag::from))
            .or_else(|| ProbabilityType::from_name(name).map(TypeTag::from))
            .or_else(|| TimeType::from_name(name).map(TypeTag::from))
    }

    /// Gets the built-in type name closest to the `name`, if it is only a typo away.
    ///
    /// # Note
    /// - A typo is at most an edit for every 3 chars of the `name`, and at least 1 edit.
    fn suggest_type_name(&self, name: &str) -> Option<&'static str> {
        let max_distance: usize = (name.chars().count() / 3).max(1);
        self.built_in_type_names()
            .map(|candidate: &'static str| (edit_distance(name, candidate), candidate))
            .filter(|(distance, _): &(usize, &'static str)| *distance <= max_distance)
            .min_by_key(|(distance, _): &(usize, &'static str)| *distance)
            .map(|(_, candidate): (usize, &'static str)| candidate)
    }

    /// Gets the names of the built-in types.
    fn built_in_type_names(&self) -> impl Iterator<Item = &'static str> {
        GeneralType::ALL
            .iter()
            .map(|general: &GeneralType| general.name())
            .chain(
                IntegerType::ALL
                    .iter()
                    .map(|integer: &IntegerType| integer.name()),
            )
            .chain(FloatType::ALL.iter().map(|float: &FloatType| float.name()))
            .chain(
                ProbabilityType::ALL
                    .iter()
                    .map(|probability: &ProbabilityType| probability.name()),
            )
            .chain(TimeType::ALL.iter().map(|time: &TimeType| time.name()))
    }
}
