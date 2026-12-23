use crate::go::{
    GO_KEYWORDS, GO_LOCALS, GO_MESSAGE_MEMBERS, GO_PREDECLARED, GO_SPECIAL_FOLDERS,
    GO_STRUCT_METHODS,
};
use crate::{ESCAPE, Language, escape, pascal_case};
use proto_packet_tree::{
    MessageField, ModNameRef, ModPathRef, StructField, TypeTag, WithCallName, WithCaseName,
    WithConfig, WithFieldName, WithTypeName,
};

/// The names a schema makes in Go.
#[must_use]
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct GoNames;

impl GoNames {
    //! Constants

    /// The language of the names.
    const LANGUAGE: Language = Language::Go;

    /// The name of the runtime package, as the generated code imports it.
    pub(crate) const RUNTIME: &'static str = "protopacket";

    /// The import path of the runtime package.
    pub(crate) const RUNTIME_PATH: &'static str = "github.com/proto-packet/proto-packet/dep/dep-go";

    /// The package of contexts, which the code of a service imports.
    pub(crate) const CONTEXT: &'static str = "context";

    /// The name of the case of a variant with an unrecognized tag number.
    pub(crate) const UNRECOGNIZED: &'static str = "Unrecognized";
}

impl GoNames {
    //! Types and Members

    /// Gets the Go name of the `type_dec`.
    ///
    /// # Note
    /// - It is the pascal case of its name or of its `go.name` config.
    pub(crate) fn type_name<T>(&self, type_dec: &T) -> String
    where
        T: WithConfig + WithTypeName,
    {
        pascal_case(Self::LANGUAGE.type_name(type_dec))
    }

    /// Gets the Go name of the `field`, before it is escaped from the names of the methods.
    pub(crate) fn field_name<F>(&self, field: &F) -> String
    where
        F: WithConfig + WithFieldName,
    {
        pascal_case(Self::LANGUAGE.field_name(field))
    }

    /// Gets the Go name of the struct `field`.
    ///
    /// # Note
    /// - A name of a method of the struct gets a trailing `_`.
    pub(crate) fn struct_field_name(&self, field: &StructField) -> String {
        let name: String = self.field_name(field);
        escape(name.as_str(), GO_STRUCT_METHODS.contains(&name.as_str()))
    }

    /// Gets the Go name of the message `field`.
    ///
    /// # Note
    /// - A name of a method of the message, or of its unknown fields, gets a trailing `_`.
    pub(crate) fn message_field_name(&self, field: &MessageField) -> String {
        let name: String = self.field_name(field);
        escape(name.as_str(), GO_MESSAGE_MEMBERS.contains(&name.as_str()))
    }

    /// Gets the Go name of the `case`, without the name of its enum or variant.
    pub(crate) fn case_name<C>(&self, case: &C) -> String
    where
        C: WithConfig + WithCaseName,
    {
        pascal_case(Self::LANGUAGE.case_name(case))
    }
}

impl GoNames {
    //! Forms

    /// Gets the name of the fn that returns how the type with the Go `type_name` is stored.
    pub(crate) fn layout_name(&self, type_name: &str) -> String {
        format!("ProtoPacketLayout{type_name}")
    }

    /// Gets the names a struct, a message or a variant with the Go `type_name` makes for its
    /// forms, in its package. (ex: `PointRef` and `NewPointRef`)
    ///
    /// # Note
    /// - A builder's names are made whether or not the type has one, so a change of its fields
    ///   never makes a conflict.
    pub(crate) fn form_names(&self, type_name: &str, is_struct: bool) -> Vec<String> {
        let mut names: Vec<String> = vec![
            self.ref_name(type_name),
            format!("New{type_name}Ref"),
            self.buf_name(type_name),
            format!("New{type_name}Buf"),
            format!("{type_name}BufOf"),
            self.view_name(type_name),
            self.view_of_name(type_name),
            self.native_view_name(type_name),
            self.ref_view_name(type_name),
            self.builder_name(type_name),
            self.builder_of_name(type_name),
        ];
        if is_struct {
            names.push(self.mut_name(type_name));
            names.push(format!("New{type_name}Mut"));
            names.push(self.view_mut_name(type_name));
            names.push(self.view_mut_of_name(type_name));
            names.push(self.native_view_mut_name(type_name));
        }
        names
    }

    /// Gets the name of the ref of the type with the Go `type_name`. (ex: `PointRef`)
    pub(crate) fn ref_name(&self, type_name: &str) -> String {
        format!("{type_name}Ref")
    }

    /// Gets the name of the buf of the type with the Go `type_name`. (ex: `PointBuf`)
    pub(crate) fn buf_name(&self, type_name: &str) -> String {
        format!("{type_name}Buf")
    }

    /// Gets the name of the mut of the struct with the Go `type_name`. (ex: `PointMut`)
    pub(crate) fn mut_name(&self, type_name: &str) -> String {
        format!("{type_name}Mut")
    }

    /// Gets the name of the shared view of the type with the Go `type_name`. (ex: `PointView`)
    pub(crate) fn view_name(&self, type_name: &str) -> String {
        format!("{type_name}View")
    }

    /// Gets the name of the fn that gets the view of a native value. (ex: `PointViewOf`)
    pub(crate) fn view_of_name(&self, type_name: &str) -> String {
        format!("{type_name}ViewOf")
    }

    /// Gets the name of the unexported view of a native value. (ex: `nativePointView`)
    pub(crate) fn native_view_name(&self, type_name: &str) -> String {
        format!("native{type_name}View")
    }

    /// Gets the name of the unexported view of a ref. (ex: `refPointView`)
    pub(crate) fn ref_view_name(&self, type_name: &str) -> String {
        format!("ref{type_name}View")
    }

    /// Gets the name of the view mut of the struct with the Go `type_name`. (ex: `PointViewMut`)
    pub(crate) fn view_mut_name(&self, type_name: &str) -> String {
        format!("{type_name}ViewMut")
    }

    /// Gets the name of the fn that gets the view mut of a struct value. (ex: `PointViewMutOf`)
    pub(crate) fn view_mut_of_name(&self, type_name: &str) -> String {
        format!("{type_name}ViewMutOf")
    }

    /// Gets the name of the unexported view mut of a struct value. (ex: `nativePoint`)
    pub(crate) fn native_view_mut_name(&self, type_name: &str) -> String {
        format!("native{type_name}")
    }

    /// Gets the name of the builder of the type with the Go `type_name`. (ex: `PointBuilder`)
    pub(crate) fn builder_name(&self, type_name: &str) -> String {
        format!("{type_name}Builder")
    }

    /// Gets the name of the fn that gets the builder of a value of the type with the Go
    /// `type_name`. (ex: `PointBuilderOf`)
    pub(crate) fn builder_of_name(&self, type_name: &str) -> String {
        format!("{type_name}BuilderOf")
    }

    /// Gets the names of the setters of a field with the Go `name` and the `type_tag`, on a buf.
    ///
    /// # Note
    /// - A list or an array has an element setter, and a map has an entry setter and an entry
    ///   remover.
    /// - A set has an element adder and an element remover.
    pub(crate) fn setter_names(&self, name: &str, type_tag: &TypeTag) -> Vec<String> {
        let mut names: Vec<String> = vec![format!("Set{name}")];
        match type_tag {
            TypeTag::List { .. } | TypeTag::Array { .. } => {
                names.push(self.element_setter_name(name));
            }
            TypeTag::Set { .. } => {
                names.push(self.element_adder_name(name));
                names.push(self.element_remover_name(name));
            }
            TypeTag::Map { .. } => {
                names.push(self.entry_setter_name(name));
                names.push(self.entry_remover_name(name));
            }
            _ => {}
        }
        names
    }

    /// Gets the name of the element setter of a list or an array. (ex: `SetNamesAt`)
    pub(crate) fn element_setter_name(&self, name: &str) -> String {
        format!("Set{name}At")
    }

    /// Gets the name of the element adder of a set with the Go `name`. (ex: `AddNamesElement`)
    pub(crate) fn element_adder_name(&self, name: &str) -> String {
        format!("Add{name}Element")
    }

    /// Gets the name of the element remover of a set. (ex: `RemoveNamesElement`)
    pub(crate) fn element_remover_name(&self, name: &str) -> String {
        format!("Remove{name}Element")
    }

    /// Gets the name of the entry setter of a map with the Go `name`. (ex: `SetNamesEntry`)
    pub(crate) fn entry_setter_name(&self, name: &str) -> String {
        format!("Set{name}Entry")
    }

    /// Gets the name of the entry remover of a map with the Go `name`. (ex: `RemoveNamesEntry`)
    pub(crate) fn entry_remover_name(&self, name: &str) -> String {
        format!("Remove{name}Entry")
    }

    /// Gets the name of the getter of a ref, from the Go `name` of its field or its case.
    ///
    /// # Note
    /// - A name of a method of the ref, which are the `methods`, gets a trailing `_`.
    pub(crate) fn getter_name(&self, name: &str, methods: &[&str]) -> String {
        escape(name, methods.contains(&name))
    }
}

impl GoNames {
    //! Services

    /// Gets the Go name of the method of the `call` or the sub-service.
    ///
    /// # Note
    /// - A method is on the interface or the client of the service alone, so no other method's name
    ///   is reserved.
    pub(crate) fn call_name<C>(&self, call: &C) -> String
    where
        C: WithCallName + WithConfig,
    {
        pascal_case(Self::LANGUAGE.call_name(call))
    }

    /// Gets the name of the wrapper of the service with the Go `type_name`. (ex: `GreeterService`)
    pub(crate) fn service_wrapper_name(&self, type_name: &str) -> String {
        format!("{type_name}Service")
    }

    /// Gets the name of the fn that creates the wrapper of the service with the Go `type_name`.
    pub(crate) fn service_constructor_name(&self, type_name: &str) -> String {
        format!("New{type_name}Service")
    }

    /// Gets the name of the client of the service with the Go `type_name`. (ex: `GreeterClient`)
    pub(crate) fn service_client_name(&self, type_name: &str) -> String {
        format!("{type_name}Client")
    }

    /// Gets the name of the fn that creates the client of the service with the Go `type_name`.
    pub(crate) fn service_client_constructor_name(&self, type_name: &str) -> String {
        format!("New{type_name}Client")
    }
}

impl GoNames {
    //! Packages

    /// Gets the name of the folder and the package of the `mod_name`.
    ///
    /// # Note
    /// - A keyword, a predeclared identifier, a special folder or the runtime gets a trailing `_`.
    pub(crate) fn package_name(&self, mod_name: ModNameRef<'_>) -> String {
        let name: &str = mod_name.value();
        let is_reserved: bool = GO_KEYWORDS.contains(&name)
            || GO_PREDECLARED.contains(&name)
            || GO_SPECIAL_FOLDERS.contains(&name)
            || name == Self::RUNTIME;
        escape(name, is_reserved)
    }

    /// Gets the folders of the package of the `mod_path`, from the target folder.
    pub(crate) fn package_folders(&self, mod_path: ModPathRef<'_>) -> Vec<String> {
        mod_path
            .mod_names()
            .map(|mod_name: ModNameRef<'_>| self.package_name(mod_name))
            .collect()
    }

    /// Gets the name of the file of the package of the `mod_path`.
    ///
    /// # Note
    /// - The `_`s are dropped, so the Go tool never reads a suffix like `_test` or `_linux`.
    pub(crate) fn file_name(&self, mod_path: ModPathRef<'_>) -> String {
        let last: String = self.package_folders(mod_path).pop().unwrap_or_default();
        format!("{}.pp.go", last.replace('_', ""))
    }

    /// Gets the name a file imports the package with, from its `name` that is unique in the file.
    ///
    /// # Note
    /// - A name of a variable of the generated code, or a name that ends with a digit like the
    ///   temporary variables, gets a trailing `_`.
    /// - So does the name of the package of contexts, which the code of a service imports.
    pub(crate) fn import_alias(&self, name: String) -> String {
        let is_local: bool = GO_LOCALS.contains(&name.as_str())
            || name == Self::CONTEXT
            || name.ends_with(|c: char| c.is_ascii_digit());
        escape(name.as_str(), is_local && !name.ends_with(ESCAPE))
    }
}
