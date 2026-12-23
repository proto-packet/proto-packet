use crate::csharp::{CSharpContext, CSharpGenerator};
use proto_packet_tree::QualifiedNameRef;

/// The C# names of a struct, a message or a variant and its forms.
///
/// # Note
/// - An identifier is declared, and a path refers to a type from anywhere.
#[must_use]
#[derive(Clone, Debug)]
pub(crate) struct FormNames {
    type_ident: String,
    type_path: String,
    codec_path: String,
    ref_ident: String,
    ref_path: String,
    buf_ident: String,
    mut_ident: String,
    mut_path: String,
    builder_ident: String,
    builder_path: String,
    view_ident: String,
    view_path: String,
    view_mut_ident: String,
    view_mut_path: String,
}

impl CSharpGenerator {
    //! Form Names

    /// Gets the names of the type with the linked `name` and the C# `type_ident`.
    pub(crate) fn form_names(
        &self,
        context: &CSharpContext,
        name: QualifiedNameRef<'_>,
        type_ident: &str,
    ) -> FormNames {
        let mut_ident: String = self.mut_ident(type_ident);
        let view_mut_ident: String = self.view_mut_ident(type_ident);
        FormNames {
            type_ident: type_ident.to_string(),
            type_path: context.type_path(name),
            codec_path: context.codec_path(name),
            ref_ident: self.ref_ident(type_ident),
            ref_path: context.ref_path(name),
            buf_ident: self.buf_ident(type_ident),
            mut_path: context.path_beside(name, mut_ident.as_str()),
            mut_ident,
            builder_ident: self.builder_ident(type_ident),
            builder_path: context.builder_path(name),
            view_ident: self.view_ident(type_ident),
            view_path: context.view_path(name),
            view_mut_path: context.path_beside(name, view_mut_ident.as_str()),
            view_mut_ident,
        }
    }
}

impl FormNames {
    //! Properties

    /// Gets the C# identifier of the type.
    pub(crate) fn type_ident(&self) -> &str {
        self.type_ident.as_str()
    }

    /// Gets the C# path of the type.
    pub(crate) fn type_path(&self) -> &str {
        self.type_path.as_str()
    }

    /// Gets the C# path of the codec.
    pub(crate) fn codec_path(&self) -> &str {
        self.codec_path.as_str()
    }

    /// Gets the C# identifier of the ref.
    pub(crate) fn ref_ident(&self) -> &str {
        self.ref_ident.as_str()
    }

    /// Gets the C# path of the ref.
    pub(crate) fn ref_path(&self) -> &str {
        self.ref_path.as_str()
    }

    /// Gets the C# identifier of the buffer.
    pub(crate) fn buf_ident(&self) -> &str {
        self.buf_ident.as_str()
    }

    /// Gets the C# identifier of the mutable ref.
    pub(crate) fn mut_ident(&self) -> &str {
        self.mut_ident.as_str()
    }

    /// Gets the C# path of the mutable ref.
    pub(crate) fn mut_path(&self) -> &str {
        self.mut_path.as_str()
    }

    /// Gets the C# identifier of the builder.
    pub(crate) fn builder_ident(&self) -> &str {
        self.builder_ident.as_str()
    }

    /// Gets the C# path of the builder.
    pub(crate) fn builder_path(&self) -> &str {
        self.builder_path.as_str()
    }

    /// Gets the C# identifier of the view.
    pub(crate) fn view_ident(&self) -> &str {
        self.view_ident.as_str()
    }

    /// Gets the C# path of the view.
    pub(crate) fn view_path(&self) -> &str {
        self.view_path.as_str()
    }

    /// Gets the C# identifier of the mutable view.
    pub(crate) fn view_mut_ident(&self) -> &str {
        self.view_mut_ident.as_str()
    }

    /// Gets the C# path of the mutable view.
    pub(crate) fn view_mut_path(&self) -> &str {
        self.view_mut_path.as_str()
    }

    /// Gets the generic arguments of the type, its ref and its codec. (ex:
    /// `<Point, PointRef, ...>`)
    pub(crate) fn ref_generics(&self) -> String {
        format!(
            "<{}, {}, {}>",
            self.type_path, self.ref_path, self.codec_path
        )
    }
}
