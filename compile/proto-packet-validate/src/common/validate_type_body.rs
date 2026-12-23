use crate::{SchemaFileValidator, ValidateError};
use proto_packet_parse::{ParseMember, TypeBodyTree};
use proto_packet_tree::{Config, TreeError, TypeName, WithComments, WithConfig, WithDeprecated};

/// A parsed member that validates to a member of a type declaration. (ex: a struct field)
pub(crate) trait ValidateMember: ParseMember {
    /// The type declaration.
    type TypeDec: WithComments + WithConfig + WithDeprecated;

    /// The member.
    type Member;

    /// Creates the type declaration with the `type_name`.
    fn new_type_dec(type_name: TypeName) -> Self::TypeDec;

    /// Validates the member.
    fn validate(&self, validator: &SchemaFileValidator<'_>) -> Result<Self::Member, ValidateError>;

    /// Adds the `member` to the `type_dec`.
    fn add_member(type_dec: &mut Self::TypeDec, member: Self::Member) -> Result<(), TreeError>;

    /// Validates the reserved statements of the `tree` and sets them on the `type_dec`.
    fn validate_reserved(
        validator: &SchemaFileValidator<'_>,
        type_dec: Option<&mut Self::TypeDec>,
        tree: &TypeBodyTree<Self>,
        errors: &mut Vec<ValidateError>,
    );

    /// Creates the error of the tree `error` of adding the member at the `index` of the `tree`.
    fn member_error(
        validator: &SchemaFileValidator<'_>,
        error: TreeError,
        tree: &TypeBodyTree<Self>,
        index: usize,
    ) -> ValidateError;
}

impl SchemaFileValidator<'_> {
    //! Type Bodies

    /// Validates a type declaration with a body of members.
    ///
    /// # Note
    /// - The errors of every part and every member are returned.
    pub(crate) fn validate_type_body<M>(
        &self,
        tree: &TypeBodyTree<M>,
    ) -> Result<M::TypeDec, Vec<ValidateError>>
    where
        M: ValidateMember,
    {
        let mut errors: Vec<ValidateError> = Vec::default();
        let mut type_dec: Option<M::TypeDec> =
            self.validate_new_type(tree.type_name, M::new_type_dec, &mut errors);
        let config: Config = self.validate_type_config(&tree.config, &mut errors);
        M::validate_reserved(self, type_dec.as_mut(), tree, &mut errors);
        self.add_members(tree, type_dec.as_mut(), &mut errors);
        self.finish_type(type_dec, config, &tree.comments, tree.deprecated, errors)
    }

    /// Validates the members of the `tree` and adds them to the `type_dec`.
    fn add_members<M>(
        &self,
        tree: &TypeBodyTree<M>,
        mut type_dec: Option<&mut M::TypeDec>,
        errors: &mut Vec<ValidateError>,
    ) where
        M: ValidateMember,
    {
        for (index, member_tree) in tree.members.iter().enumerate() {
            let member: M::Member = match member_tree.validate(self) {
                Ok(member) => member,
                Err(error) => {
                    errors.push(error);
                    continue;
                }
            };
            if let Some(type_dec) = type_dec.as_deref_mut()
                && let Err(error) = M::add_member(type_dec, member)
            {
                errors.push(M::member_error(self, error, tree, index));
            }
        }
    }
}
