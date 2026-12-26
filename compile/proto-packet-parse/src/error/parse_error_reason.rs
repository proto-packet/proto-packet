/// The reason for a parse error.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum ParseErrorReason {
    /// Expected a type declaration.
    ExpectedTypeDeclaration,

    /// Expected the type's name.
    ExpectedTypeName,

    /// Expected the field's name.
    ExpectedFieldName,

    /// Expected the case's name.
    ExpectedCaseName,

    /// Expected the call's name.
    ExpectedCallName,

    /// Expected a type tag.
    ExpectedTypeTag,

    /// Expected a tag number.
    ExpectedTagNumber,

    /// Expected a name.
    ExpectedName,

    /// Expected a number. (ex: the scale of a `fixed<P, S>`)
    ExpectedNumber,

    /// Expected a `{`.
    ExpectedOpenBrace,

    /// Expected a `}`.
    ExpectedCloseBrace,

    /// Expected a `]`.
    ExpectedCloseBracket,

    /// Expected a `<`.
    ExpectedOpenAngle,

    /// Expected a `>`.
    ExpectedCloseAngle,

    /// Expected a `,`.
    ExpectedComma,

    /// Expected a `:`.
    ExpectedColon,

    /// Expected a `=`.
    ExpectedEquals,

    /// Expected a `;`.
    ExpectedSemicolon,

    /// Expected the `returns` of a call.
    ExpectedReturns,

    /// A struct field has a tag number.
    UnexpectedTagNumber,

    /// An enum case has a type.
    UnexpectedCaseType,

    /// A message field has no tag number.
    MissingFieldTagNumber,

    /// An enum or a variant case has no tag number.
    MissingCaseTagNumber,

    /// A field or a case has more than one `box`.
    DuplicateBox,

    /// A `box` is inside a type, not in front of the type of a field or a case.
    MisplacedBox,

    /// A type declaration or a member has more than one `deprecated`.
    DuplicateDeprecated,

    /// Expected an import.
    ExpectedImport,

    /// Expected a config statement.
    ExpectedConfig,

    /// Expected a config name.
    ExpectedConfigName,

    /// Expected a config value.
    ExpectedConfigValue,

    /// A config statement of a type is after a member.
    MisplacedConfig,

    /// Expected a reserved statement.
    ExpectedReserved,

    /// Expected a tag number or a name to reserve.
    ExpectedReservedItem,

    /// A reserved statement of a type is after a member.
    MisplacedReserved,

    /// An import is after a type declaration.
    ImportAfterTypeDeclaration,

    /// A character isn't part of any token, or is rejected even in a comment.
    UnrecognizedCharacter,

    /// A type tag is nested deeper than the parser allows.
    TypeTagTooDeep,
}

impl ParseErrorReason {
    //! Properties

    /// Gets the code.
    pub const fn code(self) -> &'static str {
        match self {
            Self::ExpectedTypeDeclaration => "P_EXPECTED_TYPE_DECLARATION",
            Self::ExpectedTypeName => "P_EXPECTED_TYPE_NAME",
            Self::ExpectedFieldName => "P_EXPECTED_FIELD_NAME",
            Self::ExpectedCaseName => "P_EXPECTED_CASE_NAME",
            Self::ExpectedCallName => "P_EXPECTED_CALL_NAME",
            Self::ExpectedTypeTag => "P_EXPECTED_TYPE_TAG",
            Self::ExpectedTagNumber => "P_EXPECTED_TAG_NUMBER",
            Self::ExpectedName => "P_EXPECTED_NAME",
            Self::ExpectedNumber => "P_EXPECTED_NUMBER",
            Self::ExpectedOpenBrace => "P_EXPECTED_OPEN_BRACE",
            Self::ExpectedCloseBrace => "P_EXPECTED_CLOSE_BRACE",
            Self::ExpectedCloseBracket => "P_EXPECTED_CLOSE_BRACKET",
            Self::ExpectedOpenAngle => "P_EXPECTED_OPEN_ANGLE",
            Self::ExpectedCloseAngle => "P_EXPECTED_CLOSE_ANGLE",
            Self::ExpectedComma => "P_EXPECTED_COMMA",
            Self::ExpectedColon => "P_EXPECTED_COLON",
            Self::ExpectedEquals => "P_EXPECTED_EQUALS",
            Self::ExpectedSemicolon => "P_EXPECTED_SEMICOLON",
            Self::ExpectedReturns => "P_EXPECTED_RETURNS",
            Self::UnexpectedTagNumber => "P_UNEXPECTED_TAG_NUMBER",
            Self::UnexpectedCaseType => "P_UNEXPECTED_CASE_TYPE",
            Self::MissingFieldTagNumber => "P_MISSING_FIELD_TAG_NUMBER",
            Self::MissingCaseTagNumber => "P_MISSING_CASE_TAG_NUMBER",
            Self::DuplicateBox => "P_DUPLICATE_BOX",
            Self::MisplacedBox => "P_MISPLACED_BOX",
            Self::DuplicateDeprecated => "P_DUPLICATE_DEPRECATED",
            Self::ExpectedImport => "P_EXPECTED_IMPORT",
            Self::ExpectedConfig => "P_EXPECTED_CONFIG",
            Self::ExpectedConfigName => "P_EXPECTED_CONFIG_NAME",
            Self::ExpectedConfigValue => "P_EXPECTED_CONFIG_VALUE",
            Self::MisplacedConfig => "P_MISPLACED_CONFIG",
            Self::ExpectedReserved => "P_EXPECTED_RESERVED",
            Self::ExpectedReservedItem => "P_EXPECTED_RESERVED_ITEM",
            Self::MisplacedReserved => "P_MISPLACED_RESERVED",
            Self::ImportAfterTypeDeclaration => "P_IMPORT_AFTER_TYPE_DECLARATION",
            Self::UnrecognizedCharacter => "P_UNRECOGNIZED_CHARACTER",
            Self::TypeTagTooDeep => "P_TYPE_TAG_TOO_DEEP",
        }
    }

    /// Gets the message.
    pub const fn message(self) -> &'static str {
        match self {
            Self::ExpectedTypeDeclaration => {
                "expected `struct`, `message`, `enum`, `variant` or `service`"
            }
            Self::ExpectedTypeName => "expected the type's name",
            Self::ExpectedFieldName => "expected the field's name",
            Self::ExpectedCaseName => "expected the case's name",
            Self::ExpectedCallName => "expected the call's name",
            Self::ExpectedTypeTag => "expected a type",
            Self::ExpectedTagNumber => "expected a tag number",
            Self::ExpectedName => "expected a name",
            Self::ExpectedNumber => "expected a number",
            Self::ExpectedOpenBrace => "expected a `{`",
            Self::ExpectedCloseBrace => "expected a `}`",
            Self::ExpectedCloseBracket => "expected a `]`",
            Self::ExpectedOpenAngle => "expected a `<`",
            Self::ExpectedCloseAngle => "expected a `>`",
            Self::ExpectedComma => "expected a `,`",
            Self::ExpectedColon => "expected a `:`",
            Self::ExpectedEquals => "expected a `=`",
            Self::ExpectedSemicolon => "expected a `;`",
            Self::ExpectedReturns => "expected `returns`",
            Self::UnexpectedTagNumber => "struct fields have no tag numbers",
            Self::UnexpectedCaseType => "enum cases have no types",
            Self::MissingFieldTagNumber => "message fields need a tag number",
            Self::MissingCaseTagNumber => "enum & variant cases need a tag number",
            Self::DuplicateBox => "a field or a case can only be a `box` once",
            Self::MisplacedBox => "a `box` goes in front of the type of a field or a case",
            Self::DuplicateDeprecated => "a type or a member can only be `deprecated` once",
            Self::ExpectedImport => "expected an import",
            Self::ExpectedConfig => "expected a config statement",
            Self::ExpectedConfigName => "expected a config name",
            Self::ExpectedConfigValue => "expected `true`, `false` or a string",
            Self::MisplacedConfig => "the config of a type goes before its members",
            Self::ExpectedReserved => "expected a reserved statement",
            Self::ExpectedReservedItem => "expected a tag number or a name",
            Self::MisplacedReserved => "the reserved statements of a type go before its members",
            Self::ImportAfterTypeDeclaration => "imports must come before the type declarations",
            Self::UnrecognizedCharacter => "unrecognized character",
            Self::TypeTagTooDeep => "the type is nested too deep",
        }
    }

    /// Checks if the reason expects the first token of an import, a type declaration or a member.
    #[must_use]
    pub const fn is_item_start(self) -> bool {
        matches!(
            self,
            Self::ExpectedTypeDeclaration
                | Self::ExpectedFieldName
                | Self::ExpectedCaseName
                | Self::ExpectedCallName
                | Self::ExpectedImport
                | Self::ExpectedConfig
                | Self::ExpectedReserved
        )
    }
}
