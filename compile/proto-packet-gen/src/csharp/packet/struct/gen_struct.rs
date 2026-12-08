use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator};
use crate::{Docs, StructLayout};
use code_gen::csharp::{
    Class, Function, IfStatement, Modifier, Struct, WithFunctions, WithModifiers, WithProperties,
};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Struct as StructDec, StructField, TypeDec, WithFieldName,
};

impl CSharpGenerator {
    //! Struct

    /// Generates the class & the codec of the `structure` with the linked `name`.
    pub(crate) fn gen_struct(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        structure: &StructDec,
    ) -> Vec<String> {
        let type_ident: &str = self.type_ident(structure);
        let type_path: String = context.type_path(name);
        let codec_path: String = context.codec_path(name);
        let fields: Vec<CSharpField> = self.struct_fields(structure);
        let mut class: Class = self
            .packet_class(type_path.as_str(), type_ident)
            .with_modifier(Modifier::Sealed);
        self.add_docs(&mut class, &Docs::of_type(type_dec), None);
        for field in &fields {
            class.add_property(self.field_property(context, field));
        }
        self.add_class_members(&mut class, type_path.as_str(), codec_path.as_str());
        let layout: StructLayout = StructLayout::new(context.layout(), structure);
        let codec: Struct =
            self.gen_struct_codec(context, &fields, &layout, type_path.as_str(), type_ident);
        vec![class.to_code(), codec.to_code()]
    }

    /// Gets the fields of the `structure`.
    fn struct_fields<'a>(&self, structure: &'a StructDec) -> Vec<CSharpField<'a>> {
        let type_ident: &str = self.type_ident(structure);
        structure
            .fields()
            .iter()
            .map(|field: &StructField| {
                let name: &str = field.field_name().value();
                let ident: String = self.field_ident(field, type_ident, false);
                CSharpField::new(
                    name,
                    ident,
                    field.base_type_tag(),
                    field.is_optional(),
                    0,
                    Docs::of_member(field),
                )
            })
            .collect()
    }

    /// Generates the codec of a struct with the `fields`, the `layout` & the C# `type_path`.
    fn gen_struct_codec(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        layout: &StructLayout,
        type_path: &str,
        type_ident: &str,
    ) -> Struct {
        let size: Option<usize> = layout.is_fixed_size().then_some(layout.size());
        self.codec_struct(type_path, type_ident)
            .with_property(self.codec_size(size))
            .with_function(self.gen_struct_write(context, fields, layout, type_path))
            .with_function(self.gen_struct_read(context, fields, layout, type_path))
            .with_function(self.gen_struct_compare(context, fields, type_path))
            .with_function(self.fields_are_equal(context, fields, type_path, false))
            .with_function(self.fields_hash(context, fields, type_path, false))
            .with_function(self.fields_write_json(context, fields, type_path, false))
            .with_function(self.gen_struct_read_json(context, fields, type_path))
    }

    /// Generates the `Compare` function of the codec of a struct with the `fields`.
    ///
    /// # Note
    /// - The fields are compared in the declared order.
    fn gen_struct_compare(
        &self,
        context: &CSharpContext,
        fields: &[CSharpField],
        type_path: &str,
    ) -> Function {
        let mut function: Function = self.codec_compare(type_path);
        let compares: Vec<String> = fields
            .iter()
            .map(|field: &CSharpField| {
                let ident: &str = field.ident();
                format!(
                    "{}.Compare(x.{ident}, y.{ident})",
                    field.property_codec(context)
                )
            })
            .collect();
        let Some((last, rest)) = compares.split_last() else {
            return function.with_semi("return 0");
        };
        for (index, compare) in rest.iter().enumerate() {
            let declaration: &str = if index == 0 { "int " } else { "" };
            function.add_semi(format!("{declaration}order = {compare}"));
            function.add_statement(self.return_order());
        }
        function.with_semi(format!("return {last}"))
    }

    /// Gets the statement that returns the `order` when it isn't 0.
    fn return_order(&self) -> IfStatement {
        IfStatement::from("order != 0")
            .with_success_statements(Block::default().with_semi("return order"))
    }
}
