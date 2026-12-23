use crate::c::{CCall, CMember, CMemberName, CType, CTypeDec};
use crate::{
    Docs, GenError, Language, ProjectLayout, ServiceClients, TypeLayout, escape,
    is_c_family_reserved, named_types, snake_case, used_types, value_type_decs,
};
use proto_packet_tree::{
    DependencyFile, EnumCase, FloatType, GeneralType, IntegerType, LinkedProject, MessageField,
    ModNameRef, ModPath, ProbabilityType, QualifiedName, ServiceCall, StructField, SubService,
    TimeType, TypeDec, TypeTag, VariantCase, WithCallName, WithCaseName, WithFieldName,
    WithTypeTag,
};
use std::collections::{BTreeMap, BTreeSet};

/// The names and the C types of a linked project, which the generated files share.
#[must_use]
#[derive(Debug)]
pub(crate) struct CContext<'a> {
    project: &'a LinkedProject,
    layout: ProjectLayout,
    clients: ServiceClients,
    prefix: String,
    type_decs: Vec<CTypeDec<'a>>,
    services: Vec<CTypeDec<'a>>,
    dependency_type_decs: Vec<CTypeDec<'a>>,
    dependency_names: BTreeSet<String>,
    dependency_headers: BTreeSet<String>,
    used_dependencies: BTreeMap<QualifiedName, &'a TypeDec>,
    names: BTreeMap<String, String>,
    shapes: BTreeMap<String, (CType, CTypeDec<'a>)>,
}

impl CContext<'_> {
    //! Constants

    /// The names only C code can't have, beside the names neither C nor C++ code can have.
    ///
    /// # Note
    /// - They are the keywords of C23 that C++ doesn't have. (ex: `restrict`)
    /// - They are the lowercase macros of the headers only C has. (ex: `complex`)
    const RESERVED: [&'static str; 5] = [
        "complex",
        "imaginary",
        "noreturn",
        "restrict",
        "typeof_unqual",
    ];

    /// The members of the C struct of a message that a field can't be named.
    const MESSAGE_MEMBERS: [&'static str; 1] = ["unknown_fields"];

    /// The members of the C struct of a variant that a case can't be named.
    const VARIANT_MEMBERS: [&'static str; 2] = ["tag", "unknown"];

    /// The members of the C struct of a service that a call can't be named.
    const SERVICE_MEMBERS: [&'static str; 1] = ["state"];
}

impl<'a> CContext<'a> {
    //! Construction

    /// Creates the context of the linked `project`, with the `prefix` of every name.
    ///
    /// # Note
    /// - A service has no values, so its type declaration is apart from the others.
    ///
    /// # Errors
    /// - A dependency has no C package in its own config file.
    pub(crate) fn new(prefix: String, project: &'a LinkedProject) -> Result<Self, GenError> {
        let mut mount_packages: BTreeMap<&str, &str> = BTreeMap::default();
        for mount in project.mounts() {
            let package: &str = project
                .mount_package(mount.to_ref(), Language::C.config_mod())
                .ok_or_else(|| GenError::MissingPackage {
                    language: Language::C,
                    mount: ModPath::from(mount.to_ref()),
                })?;
            mount_packages.insert(mount.value(), package);
        }
        let type_decs: Vec<CTypeDec<'a>> = project
            .schema_files()
            .flat_map(|(mod_path, schema_file)| {
                value_type_decs(schema_file)
                    .map(move |type_dec: &TypeDec| CTypeDec { mod_path, type_dec })
            })
            .collect();
        let services: Vec<CTypeDec<'a>> = project
            .schema_files()
            .flat_map(|(mod_path, schema_file)| {
                schema_file
                    .type_decs()
                    .iter()
                    .filter(|type_dec: &&TypeDec| matches!(type_dec, TypeDec::Service(_)))
                    .map(move |type_dec: &TypeDec| CTypeDec { mod_path, type_dec })
            })
            .collect();
        let dependency_type_decs: Vec<CTypeDec<'a>> = project
            .dependency_files()
            .filter(|(_, file): &(&ModPath, &DependencyFile)| file.is_direct())
            .flat_map(|(mod_path, file): (&ModPath, &DependencyFile)| {
                file.schema_file()
                    .type_decs()
                    .iter()
                    .map(move |type_dec: &TypeDec| CTypeDec { mod_path, type_dec })
            })
            .collect();
        let mut context: Self = Self {
            project,
            layout: ProjectLayout::new(project),
            clients: ServiceClients::new(project),
            prefix,
            type_decs,
            services,
            dependency_type_decs,
            dependency_names: BTreeSet::default(),
            dependency_headers: BTreeSet::default(),
            used_dependencies: BTreeMap::default(),
            names: BTreeMap::default(),
            shapes: BTreeMap::default(),
        };
        context.names = context.type_dec_names(&mount_packages);
        context.dependency_names = context
            .dependency_type_decs
            .iter()
            .map(CTypeDec::schema_name)
            .collect();
        context.collect_used_dependencies(&mount_packages);
        context.shapes = context.collect_shapes();
        Ok(context)
    }

    /// Gets the C name of each type declaration and service, and each direct dependency type.
    fn type_dec_names(&self, mount_packages: &BTreeMap<&str, &str>) -> BTreeMap<String, String> {
        let mut names: BTreeMap<String, String> = self
            .type_decs
            .iter()
            .chain(&self.services)
            .map(|type_dec: &CTypeDec<'_>| {
                let name: &str = Language::C.type_name(type_dec.type_dec);
                let mods: String = type_dec.mod_path.value().replace('.', "_");
                let c_name: String = format!("{}{mods}_{name}", self.prefix);
                (type_dec.schema_name(), c_name)
            })
            .collect();
        for type_dec in &self.dependency_type_decs {
            let mut mod_names = type_dec.mod_path.mod_names();
            let mount: ModNameRef<'_> = mod_names
                .next()
                .expect("the schema file of a dependency is in the mod it is mounted on");
            let package: &str = mount_packages[mount.value()];
            let mods: String = mod_names
                .map(|name: ModNameRef<'_>| name.value())
                .collect::<Vec<&str>>()
                .join("_");
            let name: &str = Language::C.type_name(type_dec.type_dec);
            let c_name: String = format!("{package}_{mods}_{name}");
            names.insert(type_dec.schema_name(), c_name);
        }
        names
    }

    /// Collects the direct dependency types used by the project, and the headers that declare them.
    ///
    /// # Note
    /// - The headers also declare the clients of the sub-services of the project.
    fn collect_used_dependencies(&mut self, mount_packages: &BTreeMap<&str, &str>) {
        for service in &self.services {
            for sub_service in self.sub_services(service.type_dec) {
                let name: &QualifiedName = sub_service.service_name();
                if self.dependency_names.contains(name.value())
                    && let Some(mount) = name.mod_path().and_then(|m| m.mod_names().next())
                {
                    let header: String = format!("{}.h", mount_packages[mount.value()]);
                    self.dependency_headers.insert(header);
                }
            }
        }
        for type_dec in self.type_decs.iter().chain(&self.services) {
            for type_tag in used_types(type_dec.type_dec) {
                for name in named_types(type_tag) {
                    if self.dependency_names.contains(name.value()) {
                        let dep: &'a TypeDec = self
                            .project
                            .type_dec_with_name(name.to_ref())
                            .expect("the project must be linked");
                        self.used_dependencies.insert(name.clone(), dep);
                        if let Some(mount) = name.mod_path().and_then(|m| m.mod_names().next()) {
                            let header: String = format!("{}.h", mount_packages[mount.value()]);
                            self.dependency_headers.insert(header);
                        }
                    }
                }
            }
        }
    }

    /// Gets each shape the members of the type declarations and the calls of the services hold.
    ///
    /// # Note
    /// - A shape is a list, a set, a map, an array, an option, a box or a `fixed<P, S>`.
    /// - A shape is by its atom, with the first type declaration or service that holds it.
    fn collect_shapes(&self) -> BTreeMap<String, (CType, CTypeDec<'a>)> {
        let mut shapes: BTreeMap<String, (CType, CTypeDec<'a>)> = BTreeMap::default();
        for type_dec in &self.type_decs {
            for member in self.members(type_dec.type_dec) {
                if let Some(c_type) = &member.c_type {
                    self.collect_shape(c_type, *type_dec, &mut shapes);
                }
            }
        }
        for service in &self.services {
            for call in self.calls(service.type_dec) {
                self.collect_shape(&call.request, *service, &mut shapes);
                self.collect_shape(&call.response, *service, &mut shapes);
            }
        }
        shapes
    }

    /// Adds the `c_type` and the C types it holds to the `shapes`, with the `owner` that holds it.
    fn collect_shape(
        &self,
        c_type: &CType,
        owner: CTypeDec<'a>,
        shapes: &mut BTreeMap<String, (CType, CTypeDec<'a>)>,
    ) {
        for child in c_type.children() {
            self.collect_shape(child, owner, shapes);
        }
        if !matches!(c_type, CType::Scalar(_) | CType::Named(_)) {
            shapes
                .entry(self.atom(c_type))
                .or_insert_with(|| (c_type.clone(), owner));
        }
    }
}

impl<'a> CContext<'a> {
    //! Properties

    /// Gets the layout of the project.
    pub(crate) fn layout(&self) -> &ProjectLayout {
        &self.layout
    }

    /// Gets the prefix of every name. (ex: `app_`)
    pub(crate) fn prefix(&self) -> &str {
        &self.prefix
    }

    /// Gets the type declarations, in the order of the schema files.
    pub(crate) fn type_decs(&self) -> &[CTypeDec<'a>] {
        &self.type_decs
    }

    /// Gets the services, in the order of the schema files.
    pub(crate) fn services(&self) -> &[CTypeDec<'a>] {
        &self.services
    }

    /// Gets the direct dependency type declarations and services.
    pub(crate) fn dependency_type_decs(&self) -> &[CTypeDec<'a>] {
        &self.dependency_type_decs
    }

    /// Gets the sorted header filenames of the used direct dependencies.
    pub(crate) fn dependency_headers(&self) -> &BTreeSet<String> {
        &self.dependency_headers
    }

    /// Gets the direct dependency value types used by this project, by schema name.
    pub(crate) fn used_dependencies(&self) -> &BTreeMap<QualifiedName, &'a TypeDec> {
        &self.used_dependencies
    }

    /// Gets the shapes, by their atoms, with the first type declaration or service of each.
    pub(crate) fn shapes(&self) -> &BTreeMap<String, (CType, CTypeDec<'a>)> {
        &self.shapes
    }

    /// Gets the C name of the type declaration with the name in the schema.
    ///
    /// # Note
    /// - The project is linked, so every name is a type declaration of it.
    pub(crate) fn type_name(&self, schema_name: &str) -> &str {
        self.names
            .get(schema_name)
            .map(String::as_str)
            .unwrap_or_default()
    }

    /// Gets the C name of the `type_dec`.
    pub(crate) fn type_dec_name(&self, type_dec: &CTypeDec<'_>) -> &str {
        self.type_name(type_dec.schema_name().as_str())
    }

    /// Gets the index of the type declaration with the `name`.
    pub(crate) fn type_dec_index(&self, name: &QualifiedName) -> Option<usize> {
        self.type_decs
            .iter()
            .position(|type_dec: &CTypeDec<'_>| type_dec.schema_name() == name.value())
    }
}

impl<'a> CContext<'a> {
    //! Members

    /// Gets the fields or the cases of the `type_dec`.
    pub(crate) fn members(&self, type_dec: &'a TypeDec) -> Vec<CMember<'a>> {
        match type_dec {
            TypeDec::Struct(structure) => structure
                .fields()
                .iter()
                .map(|field: &StructField| self.struct_member(field))
                .collect(),
            TypeDec::Message(message) => message
                .fields()
                .iter()
                .map(|field: &MessageField| self.message_member(field))
                .collect(),
            TypeDec::Enum(enumeration) => enumeration
                .cases()
                .iter()
                .map(|case: &EnumCase| self.enum_member(type_dec, case))
                .collect(),
            TypeDec::Variant(variant) => variant
                .cases()
                .iter()
                .map(|case: &VariantCase| self.variant_member(type_dec, case))
                .collect(),
            TypeDec::Service(_) => Vec::default(),
        }
    }

    /// Gets the member of the struct `field`.
    fn struct_member(&self, field: &'a StructField) -> CMember<'a> {
        let is_boxed: bool = self
            .layout
            .is_held_boxed(field.is_boxed(), field.type_tag());
        CMember {
            name: CMemberName::Field(field.field_name()),
            member: self.member_ident(Language::C.field_name(field), &[]),
            constant: String::default(),
            c_type: Some(CType::member(field.type_tag(), is_boxed)),
            tag: 0,
            docs: Docs::of_member(field),
        }
    }

    /// Gets the member of the message `field`.
    fn message_member(&self, field: &'a MessageField) -> CMember<'a> {
        let is_boxed: bool = self
            .layout
            .is_held_boxed(field.is_boxed(), field.type_tag());
        CMember {
            name: CMemberName::Field(field.field_name()),
            member: self.member_ident(Language::C.field_name(field), &Self::MESSAGE_MEMBERS),
            constant: String::default(),
            c_type: Some(CType::message_field(field.type_tag(), is_boxed)),
            tag: field.tag_number().get(),
            docs: Docs::of_member(field),
        }
    }

    /// Gets the member of the enum `case` of the `type_dec`.
    fn enum_member(&self, type_dec: &TypeDec, case: &'a EnumCase) -> CMember<'a> {
        CMember {
            name: CMemberName::Case(case.case_name()),
            member: String::default(),
            constant: self.case_constant(type_dec, Language::C.case_name(case)),
            c_type: None,
            tag: case.tag_number().get(),
            docs: Docs::of_member(case),
        }
    }

    /// Gets the member of the variant `case` of the `type_dec`.
    fn variant_member(&self, type_dec: &TypeDec, case: &'a VariantCase) -> CMember<'a> {
        let ident: &str = Language::C.case_name(case);
        let c_type: Option<CType> = case.type_tag().map(|type_tag: &TypeTag| {
            CType::member(
                type_tag,
                self.layout.is_held_boxed(case.is_boxed(), type_tag),
            )
        });
        CMember {
            name: CMemberName::Case(case.case_name()),
            member: self.member_ident(snake_case(ident).as_str(), &Self::VARIANT_MEMBERS),
            constant: self.case_constant(type_dec, ident),
            c_type,
            tag: case.tag_number().get(),
            docs: Docs::of_member(case),
        }
    }

    /// Gets the calls of the `type_dec`, which are none unless it is a service.
    ///
    /// # Note
    /// - A request or a response is a value of its type tag, which is never boxed.
    pub(crate) fn calls(&self, type_dec: &'a TypeDec) -> Vec<CCall<'a>> {
        let TypeDec::Service(service) = type_dec else {
            return Vec::default();
        };
        service
            .calls()
            .iter()
            .map(|call: &'a ServiceCall| CCall {
                name: call.call_name(),
                member: self.member_ident(Language::C.call_name(call), &Self::SERVICE_MEMBERS),
                request: CType::new(call.request()),
                response: CType::new(call.response()),
                docs: Docs::of_member(call),
            })
            .collect()
    }

    /// Gets the sub-services with a client of the `type_dec`, which are none unless it is a service.
    pub(crate) fn sub_services(&self, type_dec: &'a TypeDec) -> Vec<&'a SubService> {
        match type_dec {
            TypeDec::Service(service) => self.clients.sub_services(service),
            _ => Vec::default(),
        }
    }

    /// Gets the C member of the `ident`, with a `_` after a reserved name or one of the `members`.
    fn member_ident(&self, ident: &str, members: &[&str]) -> String {
        let is_reserved: bool = is_c_family_reserved(ident)
            || Self::RESERVED.contains(&ident)
            || members.contains(&ident);
        escape(ident, is_reserved)
    }

    /// Gets the constant of the tag number of the case with the `ident` of the `type_dec`.
    fn case_constant(&self, type_dec: &TypeDec, ident: &str) -> String {
        let type_name: &str = self
            .type_decs
            .iter()
            .chain(&self.dependency_type_decs)
            .find(|c_type_dec: &&CTypeDec<'_>| std::ptr::eq(c_type_dec.type_dec, type_dec))
            .map(|c_type_dec: &CTypeDec<'_>| self.type_dec_name(c_type_dec))
            .unwrap_or_default();
        format!("{type_name}_{ident}")
    }
}

impl CContext<'_> {
    //! C Types

    /// Gets the atom of the `c_type`, its name in the names of the shapes that hold it.
    ///
    /// # Note
    /// - A scalar is its name in the schema, and a type declaration is its C name with no prefix.
    /// - A `fixed<P, S>` is `FixedP_S`.
    pub(crate) fn atom(&self, c_type: &CType) -> String {
        match c_type {
            CType::Scalar(type_tag) => self.scalar_names(type_tag).0.to_string(),
            CType::Fixed(fixed) => format!("Fixed{}_{}", fixed.precision(), fixed.scale()),
            CType::Named(name) => {
                let c_name: &str = self.type_name(name.value());
                if self.dependency_names.contains(name.value()) {
                    c_name.to_string()
                } else {
                    c_name
                        .strip_prefix(self.prefix.as_str())
                        .unwrap_or(c_name)
                        .to_string()
                }
            }
            CType::List(base) => format!("List_{}", self.atom(base)),
            CType::Set(base) => format!("Set_{}", self.atom(base)),
            CType::Map(key, value) => format!("Map_{}_{}", self.atom(key), self.atom(value)),
            CType::Array(len, base) => format!("Array{len}_{}", self.atom(base)),
            CType::Option(base) => format!("Option_{}", self.atom(base)),
            CType::OptionBox(base) => format!("OptionBox_{}", self.atom(base)),
            CType::Boxed(base) => format!("Box_{}", self.atom(base)),
        }
    }

    /// Gets the C type name of a `c_type` that isn't an array or a pointer.
    pub(crate) fn c_type_name(&self, c_type: &CType) -> String {
        match c_type {
            CType::Scalar(type_tag) => self.scalar_names(type_tag).1.to_string(),
            CType::Fixed(fixed) if fixed.is_i64() => "pp_fixed64".to_string(),
            CType::Fixed(_) => "pp_fixed128".to_string(),
            CType::Named(name) => self.type_name(name.value()).to_string(),
            _ => format!("{}{}", self.prefix, self.atom(c_type)),
        }
    }

    /// Gets the declaration of the `inner` declarator as the `c_type`. (ex: `uint8_t x[3]`)
    ///
    /// # Note
    /// - An empty `inner` gets the C type of a cast or a `sizeof`. (ex: `uint8_t[3]`)
    /// - A boxed array is a pointer to its first element, so its elements can be its own type.
    pub(crate) fn declare(&self, c_type: &CType, inner: &str) -> String {
        match c_type {
            CType::Array(len, base) => {
                if inner.starts_with('*') {
                    self.declare(base, format!("({inner})[{len}]").as_str())
                } else {
                    self.declare(base, format!("{inner}[{len}]").as_str())
                }
            }
            CType::OptionBox(base) | CType::Boxed(base) => match base.as_ref() {
                CType::Array(_, element) => self.declare(element, format!("*{inner}").as_str()),
                _ => self.declare(base, format!("*{inner}").as_str()),
            },
            _ => {
                let name: String = self.c_type_name(c_type);
                if inner.is_empty() || inner.starts_with('[') {
                    format!("{name}{inner}")
                } else {
                    format!("{name} {inner}")
                }
            }
        }
    }

    /// Gets the name of the `pp_type` of the `c_type`.
    pub(crate) fn descriptor(&self, c_type: &CType) -> String {
        match c_type {
            CType::Scalar(type_tag) => format!("pp_{}_type", self.scalar_names(type_tag).0),
            CType::Fixed(_) => format!("{}{}_type", self.prefix, self.atom(c_type)),
            _ => format!("{}_type", self.c_type_name(c_type)),
        }
    }

    /// Gets the length of every encoded value of the `c_type`, or `None` for variable lengths.
    pub(crate) fn fixed_size(&self, c_type: &CType) -> Option<usize> {
        TypeLayout::new(&self.layout, &c_type.type_tag()).value_size()
    }

    /// Gets the name in the schema and the C type of the scalar `type_tag`.
    fn scalar_names(&self, type_tag: &TypeTag) -> (&'static str, &'static str) {
        match type_tag {
            TypeTag::General(general) => (general.name(), Self::general_c_type(*general)),
            TypeTag::Integer(integer) => (integer.name(), Self::integer_c_type(*integer)),
            TypeTag::Float(float) => (float.name(), Self::float_c_type(*float)),
            TypeTag::Probability(probability) => {
                (probability.name(), Self::probability_c_type(*probability))
            }
            TypeTag::Time(time) => (time.name(), Self::time_c_type(*time)),
            _ => ("", ""),
        }
    }

    /// Gets the C type of the `general` type.
    const fn general_c_type(general: GeneralType) -> &'static str {
        match general {
            GeneralType::Boolean => "bool",
            GeneralType::Uuid => "pp_uuid",
            GeneralType::Character => "pp_char",
            GeneralType::String => "pp_string",
            GeneralType::Bitset => "pp_bitset",
            GeneralType::BigInt => "pp_bigint",
        }
    }

    /// Gets the C type of the `float` type.
    const fn float_c_type(float: FloatType) -> &'static str {
        match float {
            FloatType::Float16 => "pp_f16",
            FloatType::Float32 => "float",
            FloatType::Float64 => "double",
            FloatType::Float128 => "pp_f128",
        }
    }

    /// Gets the C type of the `probability` type.
    const fn probability_c_type(probability: ProbabilityType) -> &'static str {
        match probability {
            ProbabilityType::Probability8 => "pp_p8",
            ProbabilityType::Probability16 => "pp_p16",
            ProbabilityType::Probability32 => "pp_p32",
        }
    }

    /// Gets the C type of the `integer` type.
    const fn integer_c_type(integer: IntegerType) -> &'static str {
        match integer {
            IntegerType::UnsignedInt8 => "uint8_t",
            IntegerType::UnsignedInt16 => "uint16_t",
            IntegerType::UnsignedInt32 => "uint32_t",
            IntegerType::UnsignedInt64 => "uint64_t",
            IntegerType::UnsignedInt128 => "pp_u128",
            IntegerType::SignedInt8 => "int8_t",
            IntegerType::SignedInt16 => "int16_t",
            IntegerType::SignedInt32 => "int32_t",
            IntegerType::SignedInt64 => "int64_t",
            IntegerType::SignedInt128 => "pp_i128",
        }
    }

    /// Gets the C type of the `time` type.
    const fn time_c_type(time: TimeType) -> &'static str {
        match time {
            TimeType::Date => "pp_date",
            TimeType::Millitime => "pp_millitime",
            TimeType::Microtime => "pp_microtime",
            TimeType::Nanotime => "pp_nanotime",
            TimeType::Duration => "pp_duration",
            TimeType::TimeOfDay => "pp_timeofday",
        }
    }
}
