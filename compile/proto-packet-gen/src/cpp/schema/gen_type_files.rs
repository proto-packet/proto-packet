use crate::cpp::{CppGenerator, Header, ProjectContext, Specialization, TypeCode, VariantIncludes};
use crate::{
    GenError, GeneratedFile, GeneratedFileQueue, TypeLevels, member_types, named_type_by_value,
    named_types, snake_case,
};
use code_gen::{Block, EmptyLine, WithStatements};
use proto_packet_tree::{
    LinkedProject, ModPathRef, QualifiedName, QualifiedNameRef, SchemaFile, Service, ServiceCall,
    TypeDec, TypeTag, WithTypeName,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

impl CppGenerator {
    //! Constants

    /// The header of the runtime.
    const RUNTIME_HEADER: &str = "proto_packet/proto_packet.hpp";

    /// The header of the runtime with the services.
    const SERVICE_HEADER: &str = "proto_packet/service.hpp";

    /// The header of the runtime with the services whose calls are coroutines.
    const ASYNC_SERVICE_HEADER: &str = "proto_packet/async_service.hpp";

    /// The extension of the header with the declaration of a type.
    const DECL_EXTENSION: &str = "decl.hpp";

    /// The extension of the header of a type.
    const EXTENSION: &str = "hpp";
}

impl CppGenerator {
    //! Type Files

    /// Generates the headers of the types of the `project`.
    ///
    /// # Note
    /// - Each type is in the folder of the module of its schema file.
    /// - An enum or a service is one header.
    /// - Any other type is a declaration header and a public header.
    pub(crate) fn gen_type_files(
        &self,
        project: &LinkedProject,
        queue: &GeneratedFileQueue,
    ) -> Result<(), GenError> {
        let cx: ProjectContext = self.project_context(project)?;
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                let name: QualifiedName =
                    QualifiedName::from_parts(mod_path.to_ref(), type_dec.type_name());
                for file in self.gen_type_dec_files(&cx, name.to_ref(), type_dec) {
                    queue.push(file);
                }
            }
        }
        Ok(())
    }

    /// Gets the paths of the headers of the types of the `schema_file` with the `mod_path`.
    pub(crate) fn type_dec_paths(
        &self,
        mod_path: ModPathRef<'_>,
        schema_file: &SchemaFile,
    ) -> Vec<PathBuf> {
        let folder: PathBuf = self.mod_folder(mod_path);
        let mut paths: Vec<PathBuf> = Vec::default();
        for type_dec in schema_file.type_decs() {
            let stem: String = snake_case(Self::LANGUAGE.type_name(type_dec));
            match type_dec {
                TypeDec::Enum(_) | TypeDec::Service(_) => {
                    paths.push(folder.join(format!("{stem}.{}", Self::EXTENSION)));
                }
                TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Variant(_) => {
                    paths.push(folder.join(format!("{stem}.{}", Self::DECL_EXTENSION)));
                    paths.push(folder.join(format!("{stem}.{}", Self::EXTENSION)));
                }
            }
        }
        paths
    }

    /// Generates the headers of the `type_dec` with the linked `name`.
    fn gen_type_dec_files(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
    ) -> Vec<GeneratedFile> {
        let code: TypeCode = match type_dec {
            TypeDec::Struct(structure) => self.gen_struct(cx, name, type_dec, structure),
            TypeDec::Message(message) => self.gen_message(cx, name, type_dec, message),
            TypeDec::Variant(variant) => self.gen_variant(cx, name, type_dec, variant),
            TypeDec::Enum(enumeration) => {
                return vec![self.gen_enum_file(cx, name, type_dec, enumeration)];
            }
            TypeDec::Service(service) => {
                return vec![self.gen_service_file(cx, name, type_dec, service)];
            }
        };
        let deps: BTreeMap<QualifiedName, bool> = self.type_deps(cx, name, type_dec);
        let public: Block = Block::default()
            .with_statement(code.operators)
            .with_statement(EmptyLine::default())
            .with_statement(code.form_functions);
        vec![
            self.gen_decl_file(cx, name, &deps, code.native, code.forms, code.codec),
            self.gen_public_file(cx, name, &deps, public, code.functions),
        ]
    }

    /// Generates the header of the `enumeration` with the linked `name`.
    fn gen_enum_file(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        enumeration: &proto_packet_tree::Enum,
    ) -> GeneratedFile {
        Header::default()
            .with_includes(vec![Self::RUNTIME_HEADER.to_string()], false)
            .with_deprecated_uses(cx.uses_deprecated(name))
            .with_namespace(
                self.type_namespace(cx, name).as_str(),
                Block::default().with_statement(self.gen_enum(type_dec, enumeration)),
            )
            .with_namespace(
                "proto_packet",
                Block::default().with_statement(self.gen_enum_cases(cx, name, enumeration)),
            )
            .file(self.type_path(cx, name, Self::EXTENSION))
    }

    /// Generates the header of the `service` with the linked `name`.
    ///
    /// # Note
    /// - It includes the headers of the types of the calls, for the functions of their codecs.
    /// - It includes the headers of the services of the sub-services, for their clients.
    fn gen_service_file(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        service: &Service,
    ) -> GeneratedFile {
        let service_header: &str = if self.is_coroutines() {
            Self::ASYNC_SERVICE_HEADER
        } else {
            Self::SERVICE_HEADER
        };
        let mut angle_includes: Vec<String> = vec![service_header.to_string()];
        let mut quoted_includes: Vec<String> = Vec::default();
        let mut dep_checks: BTreeSet<QualifiedName> = BTreeSet::default();
        for dep in service
            .calls()
            .iter()
            .flat_map(|call: &ServiceCall| [call.request(), call.response()])
            .flat_map(named_types)
        {
            if cx.is_dependency(dep.to_ref()) {
                angle_includes.push(self.dependency_include(cx, dep.to_ref(), Self::EXTENSION));
                dep_checks.insert(dep.clone());
            } else {
                quoted_includes.push(self.include(cx, name, dep.to_ref(), Self::EXTENSION));
            }
        }
        for sub_service in cx.clients().sub_services(service) {
            let dep: QualifiedNameRef<'_> = sub_service.service_name().to_ref();
            if cx.is_dependency(dep) {
                angle_includes.push(self.dependency_include(cx, dep, Self::EXTENSION));
            } else {
                quoted_includes.push(self.include(cx, name, dep, Self::EXTENSION));
            }
        }
        let mut header: Header = Header::default()
            .with_includes(angle_includes, false)
            .with_includes(quoted_includes, true)
            .with_deprecated_uses(cx.uses_deprecated(name))
            .with_namespace(
                self.type_namespace(cx, name).as_str(),
                self.gen_service(cx, name, type_dec, service),
            );
        if let Some(checks) = self.gen_dependency_checks(cx, dep_checks.iter()) {
            header = header.with_namespace("proto_packet::codec", checks);
        }
        header.file(self.type_path(cx, name, Self::EXTENSION))
    }

    /// Generates the declaration header of the type with the linked `name`.
    ///
    /// # Note
    /// - It includes the declaration headers of the types its type holds by value.
    /// - For a dependency type held by value, it includes the dependency's public header so all
    ///   nested transitive dependency types are complete.
    /// - It declares the other types it holds, as a collection or a box can hold a declared type.
    /// - It declares the ref and the builder of each declared type, which its forms can hold.
    /// - It declares the buf of its type, which its ref makes.
    fn gen_decl_file(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        deps: &BTreeMap<QualifiedName, bool>,
        native: Block,
        forms: Block,
        codec: crate::cpp::Specialization,
    ) -> GeneratedFile {
        let namespace: String = self.type_namespace(cx, name);
        let mut angle_includes: Vec<String> = vec![Self::RUNTIME_HEADER.to_string()];
        let mut quoted_includes: Vec<String> = Vec::default();
        let mut declared: BTreeMap<String, Vec<String>> = BTreeMap::default();
        for (dep, is_complete) in deps {
            if cx.layout().enums().contains(dep) {
                if cx.is_dependency(dep.to_ref()) {
                    angle_includes.push(self.dependency_include(cx, dep.to_ref(), Self::EXTENSION));
                } else {
                    quoted_includes.push(self.include(cx, name, dep.to_ref(), Self::EXTENSION));
                }
            } else if *is_complete {
                if cx.is_dependency(dep.to_ref()) {
                    angle_includes.push(self.dependency_include(cx, dep.to_ref(), Self::EXTENSION));
                } else {
                    quoted_includes.push(self.include(
                        cx,
                        name,
                        dep.to_ref(),
                        Self::DECL_EXTENSION,
                    ));
                }
            } else {
                let dep_name: &str = cx.type_cpp_name(dep.to_ref());
                let declarations: &mut Vec<String> = declared
                    .entry(self.type_namespace(cx, dep.to_ref()))
                    .or_default();
                declarations.push(format!("struct {dep_name};"));
                declarations.push(format!("class {dep_name}Ref;"));
                declarations.push(format!("class {dep_name}View;"));
                if !cx.is_self_built(dep.to_ref()) {
                    declarations.push(format!("struct {dep_name}Builder;"));
                }
            }
        }
        let mut header: Header = Header::default()
            .with_includes(angle_includes, false)
            .with_includes(quoted_includes, true)
            .with_deprecated_uses(cx.uses_deprecated(name));
        let mut own: Vec<String> = declared.remove(&namespace).unwrap_or_default();
        own.push(format!("class {}Buf;", cx.type_cpp_name(name)));
        for (other, structs) in declared {
            header = header.with_namespace(other.as_str(), self.declarations(structs));
        }
        let code: Block = Block::default()
            .with_statement(self.declarations(own))
            .with_statement(EmptyLine::default())
            .with_statement(native)
            .with_statement(EmptyLine::default())
            .with_statement(forms);
        let mut codec_block: Block = Block::default().with_statement(codec);
        if !cx.is_self_built(name) {
            let cpp_type: String = self.qualified_name(cx, name);
            codec_block.add_empty_line();
            codec_block.add_statement(
                Specialization::new(format!("NativeOf<{cpp_type}Builder>"))
                    .with_body(Block::default().with_semi(format!("using type = {cpp_type}"))),
            );
        }
        header
            .with_namespace(namespace.as_str(), code)
            .with_namespace("proto_packet::codec", codec_block)
            .file(self.type_path(cx, name, Self::DECL_EXTENSION))
    }

    /// Generates the public header of the type with the linked `name`.
    ///
    /// # Note
    /// - It includes the headers of every type its type holds, for the functions of their codecs.
    fn gen_public_file(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        deps: &BTreeMap<QualifiedName, bool>,
        operators: Block,
        functions: Block,
    ) -> GeneratedFile {
        let decl: String = format!(
            "{}.{}",
            snake_case(cx.type_cpp_name(name)),
            Self::DECL_EXTENSION
        );
        let mut angle_includes: Vec<String> = Vec::default();
        let mut quoted_includes: Vec<String> = Vec::default();
        let mut dep_checks: Vec<&QualifiedName> = Vec::default();
        for dep in deps.keys() {
            if cx.is_dependency(dep.to_ref()) {
                angle_includes.push(self.dependency_include(cx, dep.to_ref(), Self::EXTENSION));
                dep_checks.push(dep);
            } else {
                quoted_includes.push(self.include(cx, name, dep.to_ref(), Self::EXTENSION));
            }
        }
        let codec_block: Block = match self.gen_dependency_checks(cx, dep_checks.into_iter()) {
            Some(checks) => Block::default()
                .with_statement(checks)
                .with_statement(EmptyLine::default())
                .with_statement(functions),
            None => functions,
        };
        Header::default()
            .with_includes(vec![decl], true)
            .with_includes(angle_includes, false)
            .with_includes(quoted_includes, true)
            .with_deprecated_uses(cx.uses_deprecated(name))
            .with_namespace(self.type_namespace(cx, name).as_str(), operators)
            .with_namespace("proto_packet::codec", codec_block)
            .file(self.type_path(cx, name, Self::EXTENSION))
    }

    /// Generates `static_assert` checks for the direct dependency types in `deps`.
    fn gen_dependency_checks<'a, I>(&self, cx: &ProjectContext, deps: I) -> Option<Block>
    where
        I: Iterator<Item = &'a QualifiedName>,
    {
        let mut deps = deps.peekable();
        deps.peek()?;
        let mut block: Block = Block::default();
        block.add_literal("// The dependencies must be of the same schemas as this code.");
        for dep in deps {
            let type_tag: TypeTag = TypeTag::Named(dep.clone());
            let cpp_name: String = self.qualified_name(cx, dep.to_ref());
            let is_enum: bool = cx.layout().is_enum(&type_tag);
            let codec: String = if is_enum {
                format!("Enum<{cpp_name}>")
            } else {
                format!("Type<{cpp_name}>")
            };
            let (is_fixed, size): (bool, usize) = match cx.layout().fixed_size(dep.to_ref()) {
                Some(size) => (true, size),
                None => (false, 0),
            };
            let levels: TypeLevels = cx.levels().named_levels(dep.to_ref());
            let (takes_levels, most_levels): (bool, usize) = if is_enum {
                (true, 0)
            } else {
                match (levels.is_counted(), levels.most()) {
                    (false, Some(most)) => (false, most),
                    _ => (true, 0),
                }
            };
            let is_never_zero: bool = cx.layout().is_never_zero(&type_tag);
            let is_ordered_by_bytes: bool = cx.layout().is_ordered_by_bytes(&type_tag);
            block.add_semi(format!(
                "static_assert(is_stored_as<{codec}>({is_fixed}, {size}, {takes_levels}, \
                 {most_levels}, {is_never_zero}, {is_ordered_by_bytes}, {is_enum}), \
                 \"`{}` is from another version of its schema\")",
                dep.value()
            ));
        }
        Some(block)
    }

    /// Gets the block of the declarations of `structs`. (ex: `struct Point;`)
    fn declarations(&self, structs: Vec<String>) -> Block {
        let mut block: Block = Block::default();
        for declaration in structs {
            block.add_literal(declaration);
        }
        block
    }
}

impl CppGenerator {
    //! Paths

    /// Gets the namespace of the type with the linked `name`.
    fn type_namespace(&self, cx: &ProjectContext, name: QualifiedNameRef<'_>) -> String {
        name.mod_path()
            .map(|mod_path: ModPathRef<'_>| self.namespace_of(cx, mod_path))
            .unwrap_or_default()
    }

    /// Gets the angle-bracket include path of a direct dependency type `to`.
    fn dependency_include(
        &self,
        cx: &ProjectContext,
        to: QualifiedNameRef<'_>,
        extension: &str,
    ) -> String {
        let mod_path: ModPathRef<'_> = to
            .mod_path()
            .expect("the type of a dependency has a mod path");
        let root: &str = cx
            .dependency_package(mod_path)
            .expect("the dependency has a package");
        let (_, rest) = mod_path.split_first();
        let folder: PathBuf =
            self.folder_of_mods(Some(root), rest.into_iter().flat_map(|r| r.mod_names()));
        let stem: String = snake_case(cx.type_cpp_name(to));
        let path: PathBuf = folder.join(format!("{stem}.{extension}"));
        self.path_parts(path.as_path()).join("/")
    }

    /// Gets the folder of the type with the linked `name`.
    fn type_folder(&self, name: QualifiedNameRef<'_>) -> PathBuf {
        name.mod_path()
            .map(|mod_path: ModPathRef<'_>| self.mod_folder(mod_path))
            .unwrap_or_default()
    }

    /// Gets the path of the header of the type with the linked `name` and the `extension`.
    ///
    /// # Note
    /// - The header is named by the snake case of the type. (ex: `http_server` for `HTTPServer`)
    fn type_path(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        extension: &str,
    ) -> PathBuf {
        let stem: String = snake_case(cx.type_cpp_name(name));
        self.type_folder(name).join(format!("{stem}.{extension}"))
    }

    /// Gets the include in the header of the type `from` of the header of the type `to`.
    ///
    /// # Note
    /// - The include is relative to the folder of the header. (ex: `../shapes/point.hpp`)
    fn include(
        &self,
        cx: &ProjectContext,
        from: QualifiedNameRef<'_>,
        to: QualifiedNameRef<'_>,
        extension: &str,
    ) -> String {
        let from_folder: PathBuf = self.type_folder(from);
        let to_path: PathBuf = self.type_path(cx, to, extension);
        let from_parts: Vec<&str> = self.path_parts(from_folder.as_path());
        let to_parts: Vec<&str> = self.path_parts(to_path.as_path());
        let common: usize = from_parts
            .iter()
            .zip(to_parts.iter())
            .take_while(|(a, b): &(&&str, &&str)| a == b)
            .count();
        let mut parts: Vec<&str> = vec![".."; from_parts.len() - common];
        parts.extend(&to_parts[common..]);
        parts.join("/")
    }

    /// Gets the parts of the `path`.
    fn path_parts<'a>(&self, path: &'a Path) -> Vec<&'a str> {
        path.iter()
            .filter_map(|part: &std::ffi::OsStr| part.to_str())
            .collect()
    }
}

impl CppGenerator {
    //! Dependencies

    /// Gets the types the `type_dec` with the linked `name` holds, but itself.
    ///
    /// # Note
    /// - A type is complete when it is held by value, so the C++ type needs its definition.
    /// - A collection or a box can hold a type that is only declared.
    /// - The initializer of the value of a variant needs the types it can include complete.
    fn type_deps(
        &self,
        cx: &ProjectContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
    ) -> BTreeMap<QualifiedName, bool> {
        let mut deps: BTreeMap<QualifiedName, bool> = BTreeMap::default();
        for (type_tag, is_boxed) in member_types(type_dec) {
            for dep in named_types(type_tag) {
                deps.entry(dep.clone()).or_default();
            }
            if !cx.layout().is_held_boxed(is_boxed, type_tag)
                && let Some(dep) = named_type_by_value(type_tag)
            {
                deps.insert(dep.clone(), true);
            }
        }
        if let TypeDec::Variant(variant) = type_dec
            && self.variant_initializer(cx, name, variant).is_some()
        {
            for dep in cx
                .variant_includes(name)
                .into_iter()
                .flat_map(VariantIncludes::types)
            {
                deps.insert(dep.clone(), true);
            }
        }
        deps.remove(name.value());
        deps
    }
}
