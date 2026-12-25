use crate::csharp::packet::forms::FormNames;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use code_gen::csharp::{
    Access, Function, IfStatement, Modifier, Property, WhileLoop, WithAccess, WithModifiers,
};
use code_gen::{Block, WithStatements};

impl CSharpGenerator {
    //! Constants

    /// The reader of JSON in the runtime.
    pub(crate) const JSON_READ: &str = "global::ProtoPacket.Codecs.JsonRead";
}

impl CSharpGenerator {
    //! Fields

    /// Creates the property of the `field` of a struct or a message.
    ///
    /// # Note
    /// - A required property can't be obsolete, so a deprecated field is obsolete when optional.
    pub(crate) fn field_property(&self, context: &CSharpContext, field: &CSharpField) -> Property {
        let fallback: String = format!("Gets or sets the <c>{}</c> field.", field.name());
        let mut property: Property = Property::from((field.ident(), field.property_type(context)))
            .with_access(Access::Public)
            .with_accessor("get")
            .with_accessor("set");
        if !field.is_optional() {
            property.add_modifier(Modifier::Required);
        }
        self.add_docs(&mut property, field.docs(), Some(fallback.as_str()));
        self.add_obsolete(
            &mut property,
            field.docs().is_deprecated() && field.is_optional(),
        );
        property
    }

    /// Creates the property of the ref of the `field`, with the C# `value`.
    pub(crate) fn ref_property(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        value: String,
    ) -> Property {
        let fallback: String = format!("Gets the <c>{}</c> field.", field.name());
        let mut property: Property = Property::from((field.form_ident(), field.ref_type(context)))
            .with_access(Access::Public)
            .with_expression(value);
        self.add_docs(&mut property, field.docs(), Some(fallback.as_str()));
        self.add_obsolete(&mut property, field.docs().is_deprecated());
        property
    }

    /// Gets the C# ref of the optional `field`, which is the `read` ref when the `condition` holds.
    pub(crate) fn present_ref(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
        condition: String,
        read: String,
    ) -> String {
        if field.is_value_option() {
            format!(
                "{condition} ? new global::ProtoPacket.Option<{}>({read}) : default",
                context.ref_type_of(field.value_tag())
            )
        } else {
            let ref_type: String = context.ref_type_of(field.value_tag());
            CSharpContext::present_or_null(ref_type.as_str(), condition.as_str(), read.as_str())
        }
    }

    /// Creates the property of the builder of the `field`.
    ///
    /// # Note
    /// - A required property can't be obsolete, so a deprecated field is obsolete when optional.
    pub(crate) fn builder_property(
        &self,
        context: &CSharpContext,
        field: &CSharpField,
    ) -> Property {
        let fallback: String = format!("Gets or inits the <c>{}</c> field.", field.name());
        let mut property: Property =
            Property::from((field.form_ident(), field.builder_type(context)))
                .with_access(Access::Public)
                .with_accessor("get")
                .with_accessor("init");
        if !field.is_optional() {
            property.add_modifier(Modifier::Required);
        }
        self.add_docs(&mut property, field.docs(), Some(fallback.as_str()));
        self.add_obsolete(
            &mut property,
            field.docs().is_deprecated() && field.is_optional(),
        );
        property
    }

    /// Creates the `AreEqual` function of the codec of a struct or a message with the `fields`.
    ///
    /// # Note
    /// - The type has the C# `type_path`, and a message compares its unknown fields last.
    pub(crate) fn fields_are_equal(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
        is_message: bool,
    ) -> Function {
        let mut function: Function = self.codec_are_equal(type_path);
        for field in fields {
            let codec: String = field.property_codec(context);
            let ident: &str = field.ident();
            let condition: String = format!("!{codec}.AreEqual(x.{ident}, y.{ident})");
            function.add_statement(
                IfStatement::from(condition)
                    .with_success_statements(Block::default().with_semi("return false")),
            );
        }
        if is_message {
            function.add_semi(
                "return global::ProtoPacket.Codecs.Messages.AreEqual(x._unknownFields, \
                 y._unknownFields)",
            );
        } else {
            function.add_semi("return true");
        }
        function
    }

    /// Creates the `Hash` function of the codec of a struct or a message with the `fields`.
    ///
    /// # Note
    /// - The type has the C# `type_path`, and a message hashes its unknown fields last.
    pub(crate) fn fields_hash(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
        is_message: bool,
    ) -> Function {
        let mut function: Function = self
            .codec_hash(type_path)
            .with_semi("global::System.HashCode hash = default");
        for field in fields {
            let codec: String = field.property_codec(context);
            function.add_semi(format!("hash.Add({codec}.Hash(value.{}))", field.ident()));
        }
        if is_message {
            function.add_semi(
                "hash.Add(global::ProtoPacket.Codecs.Messages.Hash(value._unknownFields))",
            );
        }
        function.with_semi("return hash.ToHashCode()")
    }

    /// Creates the `WriteJson` function of the codec of a struct or a message with the `fields`.
    ///
    /// # Note
    /// - The type has the C# `type_path`, and a message writes its unknown fields last.
    /// - An absent field isn't written.
    pub(crate) fn fields_write_json(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
        is_message: bool,
    ) -> Function {
        let mut function: Function = self
            .codec_write_json(type_path)
            .with_semi(Self::BELOW)
            .with_semi("writer.StartObject()");
        for (index, field) in fields.iter().enumerate() {
            let codec: String = context.codec_of(field.value_tag());
            let name: String = format!("writer.Name(\"{}\"u8)", field.name());
            if field.is_optional() {
                let local: String = format!("value{index}");
                let write: String = format!("{codec}.WriteJson(writer, {local}, levels)");
                let binding: String = field.binding(context, "value", local.as_str());
                function
                    .add_statement(IfStatement::from(binding).with_success_statements(
                        Block::default().with_semi(name).with_semi(write),
                    ));
            } else {
                function.add_semi(name);
                function.add_semi(format!(
                    "{codec}.WriteJson(writer, value.{}, levels)",
                    field.ident()
                ));
            }
        }
        if is_message {
            function.add_semi(
                "global::ProtoPacket.Codecs.Messages.WriteJson(writer, value._unknownFields)",
            );
        }
        function.with_semi("writer.EndObject()")
    }

    /// Adds the statements that read the JSON object of the `fields` to the `function`.
    ///
    /// # Note
    /// - Each field has a slot, which is set when its property is read.
    /// - The `locals` are declared after the slots.
    /// - The `other` statements read a property that isn't a field.
    pub(crate) fn add_json_fields_read(
        &self,
        function: &mut Function,
        context: &CSharpContext,
        fields: &[CSharpField],
        locals: &[&str],
        other: Block,
    ) {
        function.add_semi(format!("{}.StartObject(ref reader)", Self::JSON_READ));
        for (index, field) in fields.iter().enumerate() {
            let value_type: String = context.type_of(field.value_tag());
            function.add_semi(format!(
                "global::ProtoPacket.Codecs.JsonField<{value_type}> field{index} = default"
            ));
        }
        for local in locals {
            function.add_semi(*local);
        }
        let condition: String = format!("{}.NextProperty(ref reader)", Self::JSON_READ);
        let body: Block = self.json_property_read(context, fields, other);
        function.add_statement(WhileLoop::from(condition).with_statement(body));
    }

    /// Gets the statements that read a property of the JSON object of the `fields`.
    ///
    /// # Note
    /// - The `other` statements read a property that isn't a field.
    fn json_property_read(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        other: Block,
    ) -> Block {
        let mut branches: Vec<(String, Block)> = fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &CSharpField)| {
                let condition: String = format!("reader.ValueTextEquals(\"{}\"u8)", field.name());
                (condition, self.json_field_read(context, field, index))
            })
            .collect();
        if branches.is_empty() {
            return other;
        }
        let (condition, block): (String, Block) = branches.remove(0);
        let mut statement: IfStatement =
            IfStatement::from(condition).with_success_statements(block);
        for (condition, block) in branches {
            statement.add_else_if(condition, block);
        }
        statement.set_else_statements(other);
        Block::default().with_statement(statement)
    }

    /// Gets the statements that read the JSON property of the `field` into its slot.
    ///
    /// # Note
    /// - The `null` of an optional field leaves it absent, unless its value is an option.
    fn json_field_read(&self, context: &CSharpContext, field: &CSharpField, index: usize) -> Block {
        let method: &str = if field.is_optional() && !field.is_value_option() {
            "ReadOptional"
        } else {
            "Read"
        };
        let codec: String = context.codec_of(field.value_tag());
        Block::default().with_semi(format!(
            "field{index}.{method}<{codec}>(ref reader, levels, \"{}\")",
            field.name()
        ))
    }

    /// Gets the C# value of the property of the `field` from its JSON slot with the `index`.
    pub(crate) fn json_field_value(&self, field: &CSharpField, index: usize) -> String {
        if !field.is_optional() {
            format!("field{index}.Required(\"{}\")", field.name())
        } else if field.is_value_option() {
            format!("field{index}.Option")
        } else {
            format!("field{index}.IsSet ? field{index}.Value : null")
        }
    }

    /// Adds the statement that returns the new value of the C# `type_path` with the `fields`.
    ///
    /// # Note
    /// - The `values` are the C# values of the fields, and the `extra` are other members to set.
    pub(crate) fn add_new_value(
        &self,
        function: &mut Function,
        type_path: &str,
        fields: &[CSharpField],
        values: Vec<String>,
        extra: Option<&str>,
    ) {
        let mut members: Vec<String> = fields
            .iter()
            .zip(values)
            .map(|(field, value): (&CSharpField, String)| format!("{} = {value}", field.ident()))
            .collect();
        members.extend(extra.map(str::to_string));
        function.add_statement(self.initializer("return", type_path, members));
    }

    /// Gets the statement with the new value of the C# `type_path` with the `members` set.
    ///
    /// # Note
    /// - The `head` is the statement up to the value. (ex: `return` or `Point value =`)
    /// - A member is set by its C# assignment. (ex: `X = 1`)
    pub(crate) fn initializer(&self, head: &str, type_path: &str, members: Vec<String>) -> Block {
        if members.is_empty() {
            return Block::default().with_semi(format!("{head} new {type_path}()"));
        }
        let mut block: Block = Block::default()
            .with_literal(format!("{head} new {type_path}"))
            .with_literal("{");
        for member in members {
            block.add_literal(format!("    {member},"));
        }
        block.with_literal("};")
    }

    /// Creates the `From` function of the builder with the `names` of a struct or a message with
    /// the `fields`.
    ///
    /// # Note
    /// - The `extra` is another member to set. (the unknown fields of a message)
    pub(crate) fn fields_builder_from(
        &self,
        context: &CSharpContext,
        names: &FormNames,
        fields: &[CSharpField],
        extra: Option<&str>,
    ) -> Function {
        let function: Function = self.builder_from(names);
        let mut members: Vec<String> = fields
            .iter()
            .enumerate()
            .map(|(index, field): (usize, &CSharpField)| {
                let value: String = format!("value.{}", field.ident());
                let prefix: String = format!("x{index}_");
                let builder: String = context.builder_of(
                    &field.property_tag(),
                    field.is_boxed(),
                    value.as_str(),
                    prefix.as_str(),
                    0,
                );
                format!("{} = {builder}", field.form_ident())
            })
            .collect();
        members.extend(extra.map(str::to_string));
        function.with_statement(self.initializer("return", names.builder_path(), members))
    }
}
