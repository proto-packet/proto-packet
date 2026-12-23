use crate::csharp::packet::forms::FormNames;
use crate::csharp::{CSharpContext, CSharpField, CSharpGenerator, ViewSource};
use crate::{Docs, StructLayout};
use code_gen::csharp::{
    Class, Constructor, Function, IfStatement, Interface, Modifier, Struct, WithBaseTypes,
    WithConstructors, WithFunctions, WithModifiers, WithProperties,
};
use code_gen::{Block, Statement, WithStatements};
use proto_packet_tree::{
    QualifiedNameRef, Struct as StructDec, StructField, TypeDec, TypeTag, WithDeprecated,
    WithFieldName, WithTypeTag,
};

impl CSharpGenerator {
    //! Struct

    /// Generates the class, the codec and the forms of the `structure` with the linked `name`.
    pub(crate) fn gen_struct(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_dec: &TypeDec,
        structure: &StructDec,
    ) -> Vec<String> {
        let type_ident: &str = self.type_ident(structure);
        let names: FormNames = self.form_names(context, name, type_ident);
        let type_path: &str = names.type_path();
        let fields: Vec<CSharpField> = self.struct_fields(structure);
        let mut class: Class = self
            .packet_class(type_path, type_ident)
            .with_modifier(Modifier::Sealed)
            .with_base_type(names.view_path())
            .with_base_type(names.view_mut_path());
        let is_deprecated: bool = type_dec.is_deprecated();
        self.add_docs(&mut class, &Docs::of_type(type_dec), None);
        self.add_obsolete(&mut class, is_deprecated);
        for field in &fields {
            class.add_property(self.field_property(context, field));
        }
        for property in self.field_view_properties(context, &names, &fields, ViewSource::Native, "")
        {
            class.add_property(property);
        }
        let layout: StructLayout = StructLayout::new(context.layout(), structure);
        for function in self.native_view_mut(context, &names, &fields, &layout) {
            class.add_function(function);
        }
        self.add_class_members(&mut class, type_path, names.codec_path());
        let codec: Struct = self.gen_struct_codec(context, name, &fields, &layout, &names);
        let ref_struct: Struct = self.gen_struct_ref(context, &names, &fields, &layout);
        let buf: Class = self.gen_struct_buf(context, &names, &fields, &layout);
        let mut_struct: Struct = self.gen_struct_mut(context, &names, &fields, &layout);
        let builder: Struct = self.gen_struct_builder(context, name, &names, &fields, &layout);
        let view: Interface = self.gen_fields_view(context, &names, &fields);
        let view_mut: Interface = self.gen_struct_view_mut(context, &names, &fields, &layout);
        vec![
            class.to_code(),
            self.with_obsolete(codec, is_deprecated).to_code(),
            self.with_obsolete(ref_struct, is_deprecated).to_code(),
            self.with_obsolete(buf, is_deprecated).to_code(),
            self.with_obsolete(mut_struct, is_deprecated).to_code(),
            self.with_obsolete(builder, is_deprecated).to_code(),
            self.with_obsolete(view, is_deprecated).to_code(),
            self.with_obsolete(view_mut, is_deprecated).to_code(),
        ]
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
                let form_ident: String = self.form_field_ident(ident.as_str(), type_ident);
                CSharpField::new(
                    name,
                    ident,
                    form_ident,
                    field.base_type_tag(),
                    field.is_optional(),
                    0,
                    Docs::of_member(field),
                )
                .with_boxed(field.is_boxed())
            })
            .collect()
    }

    /// Generates the codec of a struct with the `fields`, the `layout` and the `names`.
    fn gen_struct_codec(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        fields: &[CSharpField],
        layout: &StructLayout,
        names: &FormNames,
    ) -> Struct {
        let type_path: &str = names.type_path();
        let size: Option<usize> = layout.is_fixed_size().then_some(layout.size());
        let mut codec: Struct = self
            .ref_codec_struct(type_path, names.type_ident(), names.ref_path())
            .with_property(self.codec_size(size))
            .with_function(self.gen_struct_write(context, fields, layout, type_path))
            .with_function(self.gen_struct_read(context, fields, layout, type_path))
            .with_function(self.gen_struct_validate(context, fields, layout))
            .with_function(self.codec_read_ref(names))
            .with_function(self.gen_struct_compare(context, fields, type_path))
            .with_function(self.fields_are_equal(context, fields, type_path, false))
            .with_function(self.fields_hash(context, fields, type_path, false))
            .with_function(self.fields_write_json(context, fields, type_path, false))
            .with_function(self.gen_struct_read_json(context, fields, type_path));
        if let Some(ctor) = self.gen_layout_constructor(
            context,
            name,
            format!("{}Codec", names.type_ident()).as_str(),
        ) {
            codec.add_constructor(ctor);
        }
        codec
    }

    /// Generates the static constructor checking the dependency types the layout of `name` depends on.
    pub(super) fn gen_layout_constructor(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        ident: &str,
    ) -> Option<Constructor> {
        let owned = name.into_owned();
        let mut deps = context.struct_dependencies().types(&owned).peekable();
        deps.peek()?;
        let mut ctor: Constructor = Constructor::from(format!("static {ident}"));
        for dep in deps {
            let type_tag: TypeTag = TypeTag::Named(dep.clone());
            let size: String = match context.layout().fixed_size(dep.to_ref()) {
                Some(size) => size.to_string(),
                None => format!("{}.Codec.VariableSize", CSharpContext::CODECS),
            };
            let is_never_zero: bool = context.layout().is_never_zero(&type_tag);
            ctor.add_semi(format!(
                "{}.Dependencies.Check<{}, {}>(\"{}\", {size}, {is_never_zero})",
                CSharpContext::CODECS,
                context.type_path(dep.to_ref()),
                context.codec_path(dep.to_ref()),
                dep.value(),
            ));
        }
        Some(ctor)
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
