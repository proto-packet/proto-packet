use crate::typescript::{Dialect, FileContext, FormsCode, ScriptCode, ScriptExpr};

/// The doc comment of the constructor of a buf.
const COPY_DOC: &str = "Creates a new buf of a copy of the `bytes`, which are checked to be the only encoding of a value.";

/// The way a class of a form is written.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum ClassMode {
    /// In TypeScript, with its types.
    Typed,

    /// In JavaScript, without types.
    Untyped,

    /// In a declaration file, with its types and without its code.
    Declared,
}

impl ClassMode {
    //! Properties

    /// Checks if the class has types.
    const fn is_typed(self) -> bool {
        !matches!(self, Self::Untyped)
    }
}

/// A property of a class of a form, which has a setter in a mut or a buf.
pub(crate) struct FormProperty {
    /// The lines of the doc comment.
    pub(crate) doc: Vec<String>,

    /// The name in the code.
    pub(crate) name: String,

    /// The type of the getter.
    pub(crate) get_type: String,

    /// The statements of the getter before it returns, which declare its locals.
    pub(crate) locals: Vec<String>,

    /// The value of the getter.
    pub(crate) value: ScriptExpr,

    /// The type of the value of the setter, and its statement.
    pub(crate) setter: Option<(String, ScriptExpr)>,
}

/// A method of a class of a form. (ex: the setter of an element of a list)
pub(crate) struct FormMethod {
    /// The lines of the doc comment.
    pub(crate) doc: Vec<String>,

    /// The name in the code.
    pub(crate) name: String,

    /// The parameters, each with its name and its type.
    pub(crate) params: Vec<(&'static str, String)>,

    /// The type of the result. (ex: `void`)
    pub(crate) result: &'static str,

    /// The call of the runtime that the method makes, and returns unless the result is `void`.
    pub(crate) call: ScriptExpr,
}

impl FileContext<'_> {
    //! Forms

    /// Generates the forms code, with the `types` and each class the `gen_classes` fn writes in a
    /// mode.
    ///
    /// # Note
    /// - The classes of a code file are typed in TypeScript.
    /// - A declaration file, which only JavaScript has, declares them.
    pub(crate) fn gen_forms_code<F>(&self, types: String, gen_classes: F) -> FormsCode
    where
        F: Fn(&mut ScriptCode, ClassMode),
    {
        let mut values: ScriptCode = ScriptCode::default();
        let mut declarations: ScriptCode = ScriptCode::default();
        match self.generator().dialect() {
            Dialect::TypeScript => gen_classes(&mut values, ClassMode::Typed),
            Dialect::JavaScript => {
                gen_classes(&mut values, ClassMode::Untyped);
                gen_classes(&mut declarations, ClassMode::Declared);
            }
        }
        FormsCode {
            types,
            values: values.into(),
            declarations: declarations.into(),
        }
    }

    /// Gets the doc comment of the view of the type with the `name`, of its `members`. (ex: `fields`)
    pub(crate) fn view_doc(name: &str, members: &str) -> Vec<String> {
        vec![format!(
            "The read-only {members} of {{@link {name}}}, which its native value and its forms have."
        )]
    }

    /// Opens the class with the `class_name` in the `mode`, which `extends` a class.
    ///
    /// # Note
    /// - The class `extends` a typed class, and an untyped one in JavaScript.
    /// - A typed class `implements` its view, when it has one.
    /// - The heritage clauses are on their own lines when the head doesn't fit, like Prettier does.
    /// - A class with no members is closed on the same line.
    pub(crate) fn open_form_class(
        code: &mut ScriptCode,
        mode: ClassMode,
        class_name: &str,
        extends: (&str, &str),
        implements: Option<&str>,
        is_empty: bool,
    ) {
        let (typed, untyped): (&str, &str) = extends;
        let head: String = match mode {
            ClassMode::Typed => format!("export class {class_name}"),
            ClassMode::Untyped => format!("export class {class_name}"),
            ClassMode::Declared => format!("export declare class {class_name}"),
        };
        let mut clauses: Vec<String> = vec![format!(
            "extends {}",
            if mode.is_typed() { typed } else { untyped }
        )];
        if let (true, Some(view)) = (mode.is_typed(), implements) {
            clauses.push(format!("implements {view}"));
        }
        let line: String = format!("{head} {} {{", clauses.join(" "));
        if is_empty {
            code.line(format!("{line}}}"));
        } else if code.fits(line.as_str()) || clauses.len() == 1 {
            code.open(line);
        } else {
            code.line(head);
            code.level_in();
            for clause in &clauses {
                code.line(clause);
            }
            code.outdent();
            code.open("{");
        }
    }

    /// Writes the getter of the type of the class in the `mode`, which is the codec `name`.
    pub(crate) fn gen_type_getter(code: &mut ScriptCode, mode: ClassMode, name: &str, codec: &str) {
        match mode {
            ClassMode::Typed => {
                code.annotated("protected override get $type(): ", codec, " {");
                code.level_in();
                code.line(format!("return {name};"));
                code.close("}");
            }
            ClassMode::Untyped => {
                code.open("get $type() {");
                code.line(format!("return {name};"));
                code.close("}");
            }
            ClassMode::Declared => code.annotated("protected get $type(): ", codec, ";"),
        }
    }

    /// Writes the constructor of a buf in the `mode`, which copies the bytes.
    pub(crate) fn gen_copy_constructor(code: &mut ScriptCode, mode: ClassMode) {
        code.doc(&[COPY_DOC.to_string()]);
        match mode {
            ClassMode::Typed | ClassMode::Untyped => {
                let annotation: &str = if mode.is_typed() { ": Uint8Array" } else { "" };
                code.open(format!("constructor(bytes{annotation}) {{"));
                code.line("super(pp.copy(bytes));");
                code.close("}");
            }
            ClassMode::Declared => code.line("constructor(bytes: Uint8Array);"),
        }
    }

    /// Writes the getter of the `property` in the `mode`.
    ///
    /// # Note
    /// - A JavaScript getter has its doc comment in the declaration file.
    pub(crate) fn gen_form_getter(code: &mut ScriptCode, mode: ClassMode, property: &FormProperty) {
        if mode.is_typed() {
            code.doc(property.doc.as_slice());
        }
        let FormProperty { name, get_type, .. } = property;
        match mode {
            ClassMode::Typed => {
                code.annotated(format!("get {name}(): ").as_str(), get_type, " {");
                code.level_in();
            }
            ClassMode::Untyped => code.open(format!("get {name}() {{")),
            ClassMode::Declared => {
                code.annotated(format!("get {name}(): ").as_str(), get_type, ";");
                return;
            }
        }
        for local in &property.locals {
            code.line(local);
        }
        code.expr("return ", &property.value, ";");
        code.close("}");
    }

    /// Writes the getter and the setter of the `property` in the `mode`, in a subclass.
    ///
    /// # Note
    /// - The getter gets the getter of the superclass, since a setter alone would hide it.
    pub(crate) fn gen_form_setter(code: &mut ScriptCode, mode: ClassMode, property: &FormProperty) {
        let FormProperty { name, get_type, .. } = property;
        let Some((set_type, statement)) = &property.setter else {
            return;
        };
        match mode {
            ClassMode::Typed => {
                code.annotated(format!("override get {name}(): ").as_str(), get_type, " {");
                code.level_in();
                code.line(format!("return super.{name};"));
                code.close("}");
                code.blank();
                let head: String = format!("override set {name}");
                code.annotated_param(head.as_str(), "value", set_type, " {");
                code.level_in();
                code.expr("", statement, ";");
                code.close("}");
            }
            ClassMode::Untyped => {
                code.open(format!("get {name}() {{"));
                code.line(format!("return super.{name};"));
                code.close("}");
                code.blank();
                code.open(format!("set {name}(value) {{"));
                code.expr("", statement, ";");
                code.close("}");
            }
            ClassMode::Declared => {
                code.annotated(format!("get {name}(): ").as_str(), get_type, ";");
                code.annotated_param(format!("set {name}").as_str(), "value", set_type, ";");
            }
        }
    }

    /// Writes the `method` in the `mode`.
    ///
    /// # Note
    /// - A JavaScript method has its doc comment in the declaration file, like a getter.
    /// - The parameters are on their own lines when the signature doesn't fit, like Prettier does.
    pub(crate) fn gen_form_method(code: &mut ScriptCode, mode: ClassMode, method: &FormMethod) {
        if mode.is_typed() {
            code.doc(method.doc.as_slice());
        }
        let params: Vec<String> = method
            .params
            .iter()
            .map(|(name, param_type): &(&str, String)| match mode {
                ClassMode::Untyped => name.to_string(),
                ClassMode::Typed | ClassMode::Declared => format!("{name}: {param_type}"),
            })
            .collect();
        let result: &str = method.result;
        let suffix: String = match mode {
            ClassMode::Typed => format!(": {result} {{"),
            ClassMode::Untyped => " {".to_string(),
            ClassMode::Declared => format!(": {result};"),
        };
        code.list(
            method.name.as_str(),
            ["(", "", ")"],
            &params,
            suffix.as_str(),
        );
        if mode == ClassMode::Declared {
            return;
        }
        code.level_in();
        let prefix: &str = if result == "void" { "" } else { "return " };
        code.expr(prefix, &method.call, ";");
        code.close("}");
    }
}
