use crate::{CallName, CaseName, ConfigName, FieldName, ModName, ModPath, QualifiedName, TypeName};
use std::num::NonZeroU16;

pub(crate) fn call_name(name: &str) -> CallName {
    CallName::new(name).expect("the call name is valid")
}

pub(crate) fn case_name(name: &str) -> CaseName {
    CaseName::new(name).expect("the case name is valid")
}

pub(crate) fn config_name(name: &str) -> ConfigName {
    ConfigName::new(name).expect("the config name is valid")
}

pub(crate) fn field_name(name: &str) -> FieldName {
    FieldName::new(name).expect("the field name is valid")
}

pub(crate) fn mod_name(name: &str) -> ModName {
    ModName::new(name).expect("the mod name is valid")
}

pub(crate) fn mod_path(path: &str) -> ModPath {
    ModPath::new(path).expect("the mod path is valid")
}

pub(crate) fn qualified_name(name: &str) -> QualifiedName {
    QualifiedName::new(name).expect("the qualified name is valid")
}

pub(crate) const fn tag(number: u16) -> NonZeroU16 {
    NonZeroU16::new(number).expect("the tag number isn't 0")
}

pub(crate) fn type_name(name: &str) -> TypeName {
    TypeName::new(name).expect("the type name is valid")
}
