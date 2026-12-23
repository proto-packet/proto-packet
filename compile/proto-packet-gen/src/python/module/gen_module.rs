use crate::python::{ModuleContext, ModuleSections, PyCode, PyExpr, PyImport, PythonGenerator};
use crate::{GeneratedFile, ProjectLayout, ProjectLevels, TypeLevels, imported_types};
use proto_packet_tree::{LinkedProject, ModPath, ModPathRef, QualifiedName, SchemaFile, TypeDec};
use std::collections::BTreeSet;
use std::path::PathBuf;

impl PythonGenerator {
    //! Constants

    /// The modules of the standard library the generated code can use, in order.
    const STANDARD_MODULES: [&str; 7] = [
        "abc",
        "dataclasses",
        "decimal",
        "enum",
        "struct",
        "typing",
        "uuid",
    ];
}

impl PythonGenerator {
    //! Gen Module

    /// Generates the module of the `schema_file` with the `mod_path`.
    ///
    /// # Note
    /// - The `layout` and the `levels` are those of the types of the `project`.
    /// - A module is a package when other modules are in it, so its code is its `__init__.py`.
    pub(crate) fn gen_module(
        &self,
        project: &LinkedProject,
        layout: &ProjectLayout,
        levels: &ProjectLevels,
        mod_path: &ModPath,
        schema_file: &SchemaFile,
        is_package: bool,
    ) -> GeneratedFile {
        let path: PathBuf = self.module_path(mod_path.to_ref(), is_package);
        let types: BTreeSet<&QualifiedName> = imported_types(mod_path.to_ref(), schema_file);
        let mod_paths: BTreeSet<ModPathRef<'_>> = types
            .iter()
            .filter_map(|name: &&QualifiedName| name.mod_path())
            .collect();
        let mods: Vec<ModPathRef<'_>> = mod_paths.into_iter().collect();
        let context: ModuleContext<'_> =
            ModuleContext::new(self, project, layout, levels, mod_path, &mods);
        let mut sections: ModuleSections = ModuleSections::default();
        for type_dec in schema_file.type_decs() {
            self.gen_type_dec(&context, &mut sections, type_dec);
        }
        let lazies: Vec<(String, PyExpr)> = types
            .iter()
            .map(|name: &&QualifiedName| (context.codec_ref(name), context.lazy_codec(name)))
            .collect();
        for name in &types {
            if context.is_dependency(name) {
                sections.defines.push(self.dependency_check(&context, name));
            }
        }
        let body: PyCode = self.module_body(sections, lazies);
        let mut code: PyCode = PyCode::default();
        code.line(GeneratedFile::marker_line("#"));
        if !body.is_empty() {
            code.blank();
            self.add_imports(&mut code, &context, &body, is_package);
            code.blank();
            code.blank();
            code.append(body);
        }
        GeneratedFile::new(path, code.into_text())
    }

    /// Generates the `__init__.py` of the package with the `mod_names`, which has no schema file.
    pub(crate) fn gen_package(&self, mod_names: &[String]) -> GeneratedFile {
        let mut path: PathBuf = mod_names.iter().collect();
        path.push("__init__.py");
        let mut code: PyCode = PyCode::default();
        code.line(GeneratedFile::marker_line("#"));
        GeneratedFile::new(path, code.into_text())
    }

    /// Gets the path of the file of the module with the `mod_path`, a package with `is_package`.
    pub(crate) fn module_path(&self, mod_path: ModPathRef<'_>, is_package: bool) -> PathBuf {
        let mut names: Vec<String> = self.mod_file_names(mod_path);
        if is_package {
            names.push("__init__.py".to_string());
        } else if let Some(last) = names.last_mut() {
            last.push_str(".py");
        }
        names.iter().collect()
    }

    /// Adds the code of the `type_dec` to the `sections`.
    fn gen_type_dec(
        &self,
        context: &ModuleContext<'_>,
        sections: &mut ModuleSections,
        type_dec: &TypeDec,
    ) {
        match type_dec {
            TypeDec::Struct(structure) => self.gen_struct(context, sections, structure, type_dec),
            TypeDec::Message(message) => self.gen_message(context, sections, message, type_dec),
            TypeDec::Enum(enumeration) => self.gen_enum(sections, enumeration, type_dec),
            TypeDec::Variant(variant) => self.gen_variant(context, sections, variant, type_dec),
            TypeDec::Service(service) => self.gen_service(context, sections, service, type_dec),
        }
    }

    /// Gets the code of the `sections` and the `lazies`, the codecs of the types of other modules.
    ///
    /// # Note
    /// - The classes are apart by two blank lines, and the groups of statements by one.
    fn module_body(&self, sections: ModuleSections, lazies: Vec<(String, PyExpr)>) -> PyCode {
        let mut code: PyCode = PyCode::default();
        let classes = sections.classes.into_iter().chain(sections.forms);
        for class in classes.chain(sections.codec_classes) {
            if !code.is_empty() {
                code.blank();
                code.blank();
            }
            code.append(class);
        }
        let groups: [Vec<(String, PyExpr)>; 3] = [sections.codecs, lazies, sections.constants];
        let mut is_first: bool = true;
        for group in groups.into_iter().filter(|group| !group.is_empty()) {
            if is_first {
                code.blank();
                code.blank();
                is_first = false;
            } else {
                code.blank();
            }
            for (name, value) in group {
                code.assign(name.as_str(), &value);
            }
        }
        if !sections.defines.is_empty() {
            code.blank();
            for define in &sections.defines {
                code.statement("", define, "");
            }
        }
        code
    }

    /// Gets the statement checking that the dependency type `name` is stored as expected.
    fn dependency_check(&self, context: &ModuleContext<'_>, name: &QualifiedName) -> PyExpr {
        let size: Option<usize> = context.layout().fixed_size(name.to_ref());
        let size: String = size.map_or("None".to_string(), |size: usize| size.to_string());
        let mut args: Vec<PyExpr> = vec![
            PyExpr::atom(format!("\"{}\"", name.value())),
            PyExpr::atom(context.class_ref(name)),
            PyExpr::atom(size),
        ];
        match context.type_dec(name) {
            TypeDec::Enum(_) => {
                args.push(PyExpr::atom("is_enum=True"));
                args.push(PyExpr::atom("levels=0"));
            }
            TypeDec::Variant(_) => {
                args.push(PyExpr::atom("is_variant=True"));
                let levels: TypeLevels = context.named_levels(name);
                args.extend(self.codec_level_args(levels));
            }
            TypeDec::Struct(_) | TypeDec::Message(_) | TypeDec::Service(_) => {
                let levels: TypeLevels = context.named_levels(name);
                args.extend(self.codec_level_args(levels));
            }
        }
        PyExpr::call("pps.check_dependency", args)
    }

    /// Adds the imports of the module of the `context`, whose code is the `body`.
    ///
    /// # Note
    /// - The imports are in the sections and the order of `ruff`'s import sorting.
    /// - An imported module of this project is imported from the root, with a dot per package.
    /// - An imported module of a dependency is imported from its Python package.
    fn add_imports(
        &self,
        code: &mut PyCode,
        context: &ModuleContext<'_>,
        body: &PyCode,
        is_package: bool,
    ) {
        code.line("from __future__ import annotations");
        let standard: Vec<&str> = Self::STANDARD_MODULES
            .into_iter()
            .filter(|module: &&str| body.uses(module))
            .collect();
        if !standard.is_empty() {
            code.blank();
            for module in standard {
                code.line(format!("import {module}"));
            }
        }
        code.blank();
        if body.uses("pp") {
            code.line("import proto_packet as pp");
        }
        let mut third_party: Vec<(String, &str, &str)> =
            vec![("proto_packet".to_string(), "support", "pps")];
        let mut relative: Vec<(String, &str, &str)> = Vec::default();
        for import in context.imports() {
            let import: &PyImport = import;
            let (last, packages): (&String, &[String]) =
                import.names.split_last().expect("a mod path has a name");
            match &import.package {
                Some(root) => {
                    let module: String = if packages.is_empty() {
                        root.clone()
                    } else {
                        format!("{root}.{}", packages.join("."))
                    };
                    third_party.push((module, last.as_str(), import.alias.as_str()));
                }
                None => {
                    relative.push((packages.join("."), last.as_str(), import.alias.as_str()));
                }
            }
        }
        third_party.sort_by(|a, b| {
            (
                a.0.to_ascii_lowercase(),
                a.0.as_str(),
                a.1.to_ascii_lowercase(),
                a.1,
                a.2,
            )
                .cmp(&(
                    b.0.to_ascii_lowercase(),
                    b.0.as_str(),
                    b.1.to_ascii_lowercase(),
                    b.1,
                    b.2,
                ))
        });
        for (module, last, alias) in third_party {
            code.line(format!("from {module} import {last} as {alias}"));
        }
        if relative.is_empty() {
            return;
        }
        code.blank();
        let depth: usize = context.mod_path().mod_names().count() - usize::from(!is_package);
        let dots: String = ".".repeat(depth + 1);
        relative.sort();
        for (package, last, alias) in relative {
            code.line(format!("from {dots}{package} import {last} as {alias}"));
        }
    }
}
