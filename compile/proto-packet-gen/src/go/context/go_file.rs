use crate::go::{GoContext, GoKind, GoNames};
use crate::{ProjectLayout, TypeLayout, import_aliases, imported_mod_paths};
use proto_packet_tree::{
    FixedType, FloatType, GeneralType, IntegerType, ModNameRef, ModPath, ModPathRef,
    ProbabilityType, QualifiedName, QualifiedNameRef, SchemaFile, TimeType, TypeNameRef, TypeTag,
};
use std::collections::BTreeMap;

/// The generation of the Go file of a schema file.
#[must_use]
#[derive(Debug)]
pub(crate) struct GoFile<'a> {
    context: &'a GoContext<'a>,
    mod_path: &'a ModPath,
    aliases: BTreeMap<ModPath, String>,
}

impl<'a> GoFile<'a> {
    //! Construction

    /// Creates the generation of the `schema_file` with the `mod_path`.
    ///
    /// # Note
    /// - A package is imported with its name, or with its whole path when two have the name.
    pub(crate) fn new(
        context: &'a GoContext<'a>,
        mod_path: &'a ModPath,
        schema_file: &SchemaFile,
    ) -> Self {
        let imports: Vec<ModPath> =
            imported_mod_paths(mod_path.to_ref(), schema_file, context.clients())
                .into_iter()
                .map(ModPathRef::into_owned)
                .collect();
        let folders: Vec<Vec<String>> = imports
            .iter()
            .map(|import: &ModPath| GoNames.package_folders(import.to_ref()))
            .collect();
        let aliases: BTreeMap<ModPath, String> = imports
            .into_iter()
            .zip(import_aliases(folders.as_slice()))
            .map(|(import, alias): (ModPath, String)| (import, GoNames.import_alias(alias)))
            .collect();
        Self {
            context,
            mod_path,
            aliases,
        }
    }
}

impl GoFile<'_> {
    //! Properties

    /// Gets the context of the project.
    pub(crate) fn context(&self) -> &GoContext<'_> {
        self.context
    }

    /// Gets the layout of the project.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        self.context.layout()
    }

    /// Gets the mod path of the schema file.
    pub(crate) fn mod_path(&self) -> &ModPath {
        self.mod_path
    }

    /// Gets the name of the package of the file.
    pub(crate) fn package(&self) -> String {
        let last: Option<ModNameRef<'_>> = self.mod_path.mod_names().last();
        last.map(|mod_name: ModNameRef<'_>| GoNames.package_name(mod_name))
            .unwrap_or_default()
    }

    /// Gets the imports of the file, as their aliases and their import paths.
    pub(crate) fn import_lines(&self) -> Vec<(String, String)> {
        self.aliases
            .iter()
            .map(|(mod_path, alias)| (alias.clone(), self.context.import_path(mod_path.to_ref())))
            .collect()
    }

    /// Gets the layout of the `type_tag`.
    pub(crate) fn type_layout(&self, type_tag: &TypeTag) -> TypeLayout {
        TypeLayout::new(self.layout(), type_tag)
    }

    /// Checks if the type of the file with the `type_name` has a builder that isn't its Go type.
    pub(crate) fn has_builder(&self, type_name: TypeNameRef<'_>) -> bool {
        let name: QualifiedName = QualifiedName::from_parts(self.mod_path.to_ref(), type_name);
        self.context.is_built(&TypeTag::Named(name))
    }
}

impl GoFile<'_> {
    //! Types

    /// Gets the Go name of the named type, with the package when it is another file's.
    pub(crate) fn named_type(&self, name: QualifiedNameRef<'_>) -> String {
        self.qualify(name, self.context.named(name).name.as_str())
    }

    /// Gets the package-level `item` of the package of the named type, qualified when it is
    /// another file's.
    pub(crate) fn qualify(&self, name: QualifiedNameRef<'_>, item: &str) -> String {
        let mod_path: &ModPath = &self.context.named(name).mod_path;
        match self.aliases.get(mod_path) {
            Some(alias) => format!("{alias}.{item}"),
            None => item.to_string(),
        }
    }

    /// Gets the Go type of a value of the `type_tag`.
    pub(crate) fn go_type(&self, type_tag: &TypeTag) -> String {
        match type_tag {
            TypeTag::General(general) => Self::general_type(*general).to_string(),
            TypeTag::Integer(integer) => Self::integer_type(*integer).to_string(),
            TypeTag::Float(float) => Self::float_type(*float).to_string(),
            TypeTag::Fixed(fixed) => Self::fixed_type(*fixed),
            TypeTag::Probability(probability) => Self::probability_type(*probability).to_string(),
            TypeTag::Time(time) => Self::time_type(*time).to_string(),
            TypeTag::Named(name) => self.named_type(name.to_ref()),
            TypeTag::List { base } | TypeTag::Set { base } => {
                format!("[]{}", self.element_type(base))
            }
            TypeTag::Array { len, base } => format!("[{len}]{}", self.element_type(base)),
            TypeTag::Map { key, value } => {
                if self.context.is_comparable(key) {
                    format!("map[{}]{}", self.go_type(key), self.go_type(value))
                } else {
                    format!(
                        "[]protopacket.Entry[{}, {}]",
                        self.go_type(key),
                        self.go_type(value)
                    )
                }
            }
            TypeTag::Option { base } => format!("protopacket.Option[{}]", self.go_type(base)),
        }
    }

    /// Gets the Go type of an element of a list or an array, where a `u8` is a `byte`.
    pub(crate) fn element_type(&self, base: &TypeTag) -> String {
        match base {
            TypeTag::Integer(IntegerType::UnsignedInt8) => "byte".to_string(),
            _ => self.go_type(base),
        }
    }

    /// Gets the Go type of a member of the `type_tag`, boxed or not.
    ///
    /// # Note
    /// - A boxed value is a pointer, and a boxed optional value is a pointer that is nil when
    ///   absent.
    pub(crate) fn member_type(&self, is_boxed: bool, type_tag: &TypeTag) -> String {
        if !self.context.is_pointer(is_boxed, type_tag) {
            return self.go_type(type_tag);
        }
        match type_tag {
            TypeTag::Option { base } => format!("*{}", self.go_type(base)),
            _ => format!("*{}", self.go_type(type_tag)),
        }
    }

    /// Gets the Go type of the `general` type.
    const fn general_type(general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "bool",
            GeneralType::Uuid => "protopacket.UUID",
            GeneralType::Character => "rune",
            GeneralType::String => "string",
            GeneralType::Bitset => "protopacket.Bitset",
            GeneralType::BigInt => "protopacket.BigInt",
        }
    }

    /// Gets the Go type of the `float` type.
    const fn float_type(float: FloatType) -> &'static str {
        match float {
            FloatType::Float16 => "protopacket.Float16",
            FloatType::Float32 => "float32",
            FloatType::Float64 => "float64",
            FloatType::Float128 => "protopacket.Float128",
        }
    }

    /// Gets the Go type of the `fixed` type, with its precision and its scale as type arguments.
    fn fixed_type(fixed: FixedType) -> String {
        let width: u8 = if fixed.is_i64() { 64 } else { 128 };
        format!("protopacket.Fixed{width}[{}]", Self::fixed_digits(fixed))
    }

    /// Gets the type arguments of the precision and the scale of the `fixed` type.
    pub(crate) fn fixed_digits(fixed: FixedType) -> String {
        format!(
            "protopacket.D{}, protopacket.D{}",
            fixed.precision(),
            fixed.scale()
        )
    }

    /// Gets the Go type of the `probability` type.
    const fn probability_type(probability: ProbabilityType) -> &'static str {
        match probability {
            ProbabilityType::Probability8 => "protopacket.Probability8",
            ProbabilityType::Probability16 => "protopacket.Probability16",
            ProbabilityType::Probability32 => "protopacket.Probability32",
        }
    }

    /// Gets the Go type of the `integer` type.
    const fn integer_type(integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt8 => "uint8",
            IntegerType::UnsignedInt16 => "uint16",
            IntegerType::UnsignedInt32 => "uint32",
            IntegerType::UnsignedInt64 => "uint64",
            IntegerType::UnsignedInt128 => "protopacket.Uint128",
            IntegerType::SignedInt8 => "int8",
            IntegerType::SignedInt16 => "int16",
            IntegerType::SignedInt32 => "int32",
            IntegerType::SignedInt64 => "int64",
            IntegerType::SignedInt128 => "protopacket.Int128",
        }
    }

    /// Gets the Go type of the `time` type.
    const fn time_type(time: TimeType) -> &'static str {
        match time {
            TimeType::Nanotime => "protopacket.Nanotime",
            TimeType::Microtime => "protopacket.Microtime",
            TimeType::Millitime => "protopacket.Millitime",
            TimeType::Date => "protopacket.Date",
            TimeType::Duration => "protopacket.Duration",
            TimeType::TimeOfDay => "protopacket.TimeOfDay",
        }
    }

    /// Gets the kind of the `type_tag`, when it is a named type.
    pub(crate) fn kind(&self, type_tag: &TypeTag) -> Option<GoKind> {
        self.context.kind(type_tag)
    }
}
