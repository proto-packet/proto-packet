use crate::Docs;
use crate::java::{JavaGenerator, Primitive};
use crate::jvm::{JvmField, JvmFile, JvmTypes};
use code_gen::WithStatements;
use code_gen::java::{
    Access, Field, Function, Signature, Var, WithAccess, WithComments, WithResult, WithVarParams,
};

/// A field of a struct or a message, with how it is stored.
pub(crate) struct StoredField<'a> {
    /// The field.
    pub(crate) field: JvmField<'a>,

    /// The docs.
    pub(crate) docs: Docs,
}

impl StoredField<'_> {
    //! Storage

    /// Gets the primitive the value is stored as.
    pub(crate) fn primitive(&self) -> Option<Primitive> {
        self.field.primitive()
    }

    /// Checks if the field has a flag that tells if its primitive value is present.
    pub(crate) fn has_flag(&self) -> bool {
        self.field.is_optional && self.primitive().is_some()
    }

    /// Gets the expression of the stored value of the `owner`. (ex: `this.x`)
    pub(crate) fn stored(&self, owner: &str) -> String {
        format!("{owner}.{}", self.field.name)
    }

    /// Gets the expression that checks if the value of the `owner` is present.
    pub(crate) fn is_present(&self, owner: &str) -> String {
        if self.has_flag() {
            format!("{owner}.{}", self.field.has())
        } else {
            format!("{owner}.{} != null", self.field.name)
        }
    }
}

impl JavaGenerator {
    //! Fields

    /// Gets the Java fields that store the `field`.
    pub(crate) fn gen_stored_fields(&self, file: &JvmFile<'_>, field: &StoredField) -> Vec<Field> {
        let java_type: String = match field.primitive() {
            Some(primitive) => primitive.stored().to_string(),
            None => self.ref_type(file, field.field.type_tag),
        };
        let mut fields: Vec<Field> =
            vec![Field::from((field.field.name.as_str(), java_type)).with_access(Access::Private)];
        if field.has_flag() {
            fields.push(
                Field::from((field.field.has().as_str(), "boolean")).with_access(Access::Private),
            );
        }
        fields
    }
}

impl JavaGenerator {
    //! Accessors

    /// Generates the functions of the `field` of the type with the `noun`. (ex: `struct`)
    pub(crate) fn gen_field_functions(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        noun: &str,
    ) -> Vec<Function> {
        let mut functions: Vec<Function> = vec![self.gen_getter(file, field)];
        if field.field.is_optional {
            functions.push(self.gen_has(field));
        }
        if let Some(or_default) = field.field.or_default() {
            functions.push(self.gen_or_default(field, or_default.as_str()));
        }
        if let Some(raw_getter) = field.field.raw_getter() {
            functions.push(self.gen_raw_getter(field, raw_getter.as_str()));
        }
        functions.push(self.gen_setter(file, field));
        functions.push(self.gen_wither(file, field, noun));
        if field.field.is_optional {
            functions.push(self.gen_clear(field));
            functions.push(self.gen_without(file, field, noun));
        }
        if field.docs.is_deprecated() {
            for function in &mut functions {
                self.add_deprecated(function);
            }
        }
        functions
    }

    /// Gets the code name of the `field` in a doc comment.
    pub(crate) fn doc_name(&self, field: &StoredField) -> String {
        format!("{{@code {}}}", field.field.schema_name)
    }

    /// Generates the getter of the `field`.
    fn gen_getter(&self, file: &JvmFile<'_>, field: &StoredField) -> Function {
        let value_type: String = self.value_type(file, field.field.type_tag);
        let stored: String = field.stored("this");
        let (result, statement, returns): (String, String, &str) = if !field.field.is_optional {
            let value: String = match field.primitive() {
                Some(primitive) => primitive.to_value(file, stored.as_str()),
                None => stored,
            };
            (value_type, value, "the value")
        } else {
            let optional: String = file.util("Optional");
            let result: String =
                format!("{optional}<{}>", self.ref_type(file, field.field.type_tag));
            let value: String = match field.primitive() {
                Some(primitive) => format!(
                    "{} ? {optional}.of({}) : {optional}.empty()",
                    field.is_present("this"),
                    primitive.to_value(file, stored.as_str())
                ),
                None => format!("{optional}.ofNullable({stored})"),
            };
            (result, value, "the value, if it is present")
        };
        let mut function: Function = self.gen_public_function(field.field.name.as_str(), result);
        self.add_comments_or(
            &mut function,
            field.docs.comments(),
            format!("Gets {}.", self.doc_name(field)).as_str(),
        );
        function.add_comment("");
        function.add_comment(format!(" @return {returns}"));
        function.with_semi(format!("return {statement}"))
    }

    /// Generates the function that checks if the `field` is present.
    fn gen_has(&self, field: &StoredField) -> Function {
        let mut function: Function =
            self.gen_public_function(field.field.has().as_str(), "boolean");
        function.add_comment(format!(" Checks if {} is present.", self.doc_name(field)));
        function.add_comment("");
        function.add_comment(" @return whether it is present");
        function.with_semi(format!("return {}", field.is_present("this")))
    }

    /// Generates the function with the `name` that gets the number of the `field`, or 0.
    fn gen_or_default(&self, field: &StoredField, name: &str) -> Function {
        let primitive: Primitive = field
            .primitive()
            .expect("an optional number is a primitive");
        let zero: &str = if primitive == Primitive::Bool {
            "false"
        } else {
            "0"
        };
        let mut function: Function = self.gen_public_function(name, primitive.stored());
        function.add_comment(format!(
            " Gets {}, or {zero} if it is absent.",
            self.doc_name(field)
        ));
        function.add_comment("");
        function.add_comment(" @return the value");
        function.with_semi(format!("return {}", field.stored("this")))
    }

    /// Generates the function with the `name` that gets the stored number of a time `field`.
    fn gen_raw_getter(&self, field: &StoredField, name: &str) -> Function {
        let primitive: Primitive = field.primitive().expect("a time is a primitive");
        let unit: &str = match primitive {
            Primitive::Date => "days since 1970-01-01",
            Primitive::Microtime => "microseconds",
            Primitive::Millitime => "milliseconds",
            Primitive::TimeOfDay => "nanoseconds since midnight",
            _ => "nanoseconds",
        };
        let mut function: Function = self.gen_public_function(name, primitive.stored());
        function.add_comment(format!(
            " Gets {} as its number of {unit}, without creating its value.",
            self.doc_name(field)
        ));
        function.add_comment("");
        if field.field.is_optional {
            function.add_comment(" @return the number, or 0 if it is absent");
        } else {
            function.add_comment(" @return the number");
        }
        function.with_semi(format!("return {}", field.stored("this")))
    }

    /// Generates the setter of the `field`.
    fn gen_setter(&self, file: &JvmFile<'_>, field: &StoredField) -> Function {
        let name: String = field.field.name.clone();
        let value_type: String = self.param_type(file, field.field.type_tag);
        let mut function: Function = Function::from(
            Signature::from(field.field.function("set"))
                .with_param(Var::from((name.as_str(), value_type.as_str()))),
        )
        .with_access(Access::Public);
        function.add_comment(format!(" Sets {}.", self.doc_name(field)));
        function.add_comment("");
        function.add_comment(format!(" @param {name} the value"));
        self.add_set_statements(file, &mut function, field, name.as_str());
        function
    }

    /// Adds the statements that set the `field` of `this` to the `value` to the `target`.
    pub(crate) fn add_set_statements<S>(
        &self,
        file: &JvmFile<'_>,
        target: &mut S,
        field: &StoredField,
        value: &str,
    ) where
        S: WithStatements,
    {
        let stored: String = field.stored("this");
        match field.primitive() {
            Some(primitive) => {
                target.add_semi(format!("{stored} = {}", primitive.to_stored(file, value)));
                if field.has_flag() {
                    target.add_semi(format!("this.{} = true", field.field.has()));
                }
            }
            None => target.add_semi(format!(
                "{stored} = {}",
                self.stored_ref(file, field.field.type_tag, value)
            )),
        }
    }

    /// Generates the function that sets the `field` and returns the type with the `noun`.
    fn gen_wither(&self, file: &JvmFile<'_>, field: &StoredField, noun: &str) -> Function {
        let name: String = field.field.name.clone();
        let value_type: String = self.param_type(file, field.field.type_tag);
        let mut function: Function = Function::from(
            Signature::from(field.field.function("with"))
                .with_result(file.type_name())
                .with_param(Var::from((name.as_str(), value_type.as_str()))),
        )
        .with_access(Access::Public);
        function.add_comment(format!(" Sets {}.", self.doc_name(field)));
        function.add_comment("");
        function.add_comment(format!(" @param {name} the value"));
        function.add_comment(format!(" @return this {noun}"));
        function
            .with_semi(format!("this.{}({name})", field.field.function("set")))
            .with_semi("return this")
    }

    /// Generates the function that clears the `field`.
    pub(crate) fn gen_clear(&self, field: &StoredField) -> Function {
        let mut function: Function = Function::from(Signature::from(field.field.function("clear")))
            .with_access(Access::Public);
        function.add_comment(format!(" Clears {}.", self.doc_name(field)));
        match field.primitive() {
            Some(primitive) => function
                .with_semi(format!("{} = {}", field.stored("this"), primitive.zero()))
                .with_semi(format!("this.{} = false", field.field.has())),
            None => function.with_semi(format!("{} = null", field.stored("this"))),
        }
    }

    /// Generates the function that clears the `field` and returns the type with the `noun`.
    pub(crate) fn gen_without(
        &self,
        file: &JvmFile<'_>,
        field: &StoredField,
        noun: &str,
    ) -> Function {
        let mut function: Function =
            self.gen_public_function(field.field.function("without").as_str(), file.type_name());
        function.add_comment(format!(" Clears {}.", self.doc_name(field)));
        function.add_comment("");
        function.add_comment(format!(" @return this {noun}"));
        function
            .with_semi(format!("this.{}()", field.field.function("clear")))
            .with_semi("return this")
    }
}

impl JavaGenerator {
    //! Functions

    /// Creates a public function with the `name` and the `result`, and no parameters.
    pub(crate) fn gen_public_function<S>(&self, name: &str, result: S) -> Function
    where
        S: Into<String>,
    {
        Function::from(Signature::from(name).with_result(result.into())).with_access(Access::Public)
    }
}
