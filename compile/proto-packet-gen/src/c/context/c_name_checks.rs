use crate::c::{CCall, CContext, CGenerator, CMember, CType, CTypeDec};
use crate::{GenError, NameErrors};
use proto_packet_tree::{
    CaseNameRef, EnumCase, MessageField, QualifiedName, StructField, SubService, TypeDec,
    TypeNameRef, VariantCase, WithCallName, WithCaseName, WithFieldName, WithTypeName,
};
use std::collections::BTreeMap;

impl CContext<'_> {
    //! Name Checks

    /// Checks that no two names of the generated code are the same.
    ///
    /// # Note
    /// - The names of the members of each type declaration and service are checked first.
    /// - Every other name is global in C, so the names of all the types are checked together.
    pub(crate) fn check_names(&self) -> Result<(), GenError> {
        for type_dec in self.type_decs().iter().chain(self.services()) {
            self.check_member_names(type_dec)?;
        }
        let mut names: Vec<(CTypeDec<'_>, String)> = Vec::default();
        for type_dec in self.type_decs().iter().chain(self.services()) {
            for name in self.type_dec_global_names(type_dec) {
                names.push((*type_dec, name));
            }
        }
        for (atom, (c_type, owner)) in self.shapes() {
            for name in self.shape_global_names(atom, c_type) {
                names.push((*owner, name));
            }
        }
        for (view, (c_type, owner)) in self.view_shapes() {
            names.push((owner, view.clone()));
            for function in CGenerator::view_functions(self, &view, &c_type) {
                names.push((owner, function.name));
            }
        }
        self.check_dependency_names(&names)?;
        match NameErrors::find_conflict(names) {
            Some((first, second, name)) => {
                let errors: NameErrors<'_> = NameErrors::new(CGenerator::LANGUAGE, second.mod_path);
                let first: TypeNameRef<'_> = first.type_dec.type_name();
                Err(errors.type_conflict(first, second.type_dec.type_name(), name))
            }
            None => Ok(()),
        }
    }

    /// Checks that no global name of this project conflicts with a direct dependency's type names.
    fn check_dependency_names(&self, names: &[(CTypeDec<'_>, String)]) -> Result<(), GenError> {
        if self.dependency_type_decs().is_empty() {
            return Ok(());
        }
        let mut dependency_names: BTreeMap<String, QualifiedName> = BTreeMap::default();
        for type_dec in self.dependency_type_decs() {
            let qualified: QualifiedName = type_dec.qualified_name();
            for name in self.type_dec_global_names(type_dec) {
                dependency_names.insert(name, qualified.clone());
            }
        }
        for (owner, name) in names {
            if let Some(dependency_type) = dependency_names.get(name.as_str()) {
                return Err(GenError::DependencyTypeConflict {
                    language: CGenerator::LANGUAGE,
                    mod_path: owner.mod_path.clone(),
                    type_name: owner.type_dec.type_name().into(),
                    dependency_type: dependency_type.clone(),
                    name: name.clone(),
                });
            }
        }
        Ok(())
    }

    /// Gets the global names the `type_dec` makes, with those of its forms.
    ///
    /// # Note
    /// - A service also makes its client, and the client's functions when it has calls or
    ///   sub-services.
    fn type_dec_global_names(&self, type_dec: &CTypeDec<'_>) -> Vec<String> {
        let name: &str = self.type_dec_name(type_dec);
        let suffixes: &[&str] = match type_dec.type_dec {
            TypeDec::Service(_) => &CGenerator::SERVICE_SUFFIXES,
            _ => &CGenerator::TYPE_SUFFIXES,
        };
        let mut names: Vec<String> = vec![name.to_string()];
        for suffix in suffixes {
            names.push(format!("{name}_{suffix}"));
        }
        for member in self.members(type_dec.type_dec) {
            if !member.constant.is_empty() {
                names.push(member.constant);
            }
        }
        let forms: &[&str] = match type_dec.type_dec {
            TypeDec::Struct(_) => &["Ref", "Buf", "Mut", "ViewMut"],
            TypeDec::Message(_) | TypeDec::Variant(_) => &["Ref", "Buf"],
            TypeDec::Enum(_) | TypeDec::Service(_) => &[],
        };
        for form in forms {
            names.push(format!("{name}{form}"));
        }
        for function in CGenerator::form_functions(self, type_dec) {
            names.push(function.name);
        }
        if let TypeDec::Service(_) = type_dec.type_dec {
            names.push(CGenerator::client_name(name));
            for sub_service in self.sub_services(type_dec.type_dec) {
                names.push(CGenerator::sub_service_function_name(name, sub_service));
            }
            for call in self.calls(type_dec.type_dec) {
                names.push(CGenerator::client_function_name(name, &call));
            }
        }
        names
    }

    /// Gets the global names the shape with the `atom` makes.
    fn shape_global_names(&self, atom: &str, c_type: &CType) -> Vec<String> {
        let name: String = format!("{}{atom}", self.prefix());
        let mut names: Vec<String> = vec![format!("{name}_type"), format!("{name}_info")];
        if c_type.is_shape_struct() {
            names.push(name.clone());
        }
        if matches!(c_type, CType::Map(_, _)) {
            names.push(format!("{name}_Entry"));
        }
        names
    }
}

impl CContext<'_> {
    //! Member Name Checks

    /// Checks that no two members or constants of the `type_dec` are the same.
    ///
    /// # Note
    /// - The members are in the order of the fields, the cases or the calls of the `type_dec`.
    fn check_member_names(&self, type_dec: &CTypeDec<'_>) -> Result<(), GenError> {
        let errors: NameErrors<'_> = NameErrors::new(CGenerator::LANGUAGE, type_dec.mod_path);
        let type_name: TypeNameRef<'_> = type_dec.type_dec.type_name();
        let members: Vec<CMember<'_>> = self.members(type_dec.type_dec);
        let member = |member: &CMember<'_>| member.member.clone();
        let constant = |member: &CMember<'_>| member.constant.clone();
        match type_dec.type_dec {
            TypeDec::Struct(structure) => errors.check_fields(
                type_name,
                structure
                    .fields()
                    .iter()
                    .map(StructField::field_name)
                    .zip(members.iter().map(member)),
            ),
            TypeDec::Message(message) => errors.check_fields(
                type_name,
                message
                    .fields()
                    .iter()
                    .map(MessageField::field_name)
                    .zip(members.iter().map(member)),
            ),
            TypeDec::Enum(enumeration) => errors.check_cases(
                type_name,
                enumeration
                    .cases()
                    .iter()
                    .map(EnumCase::case_name)
                    .zip(members.iter().map(constant)),
            ),
            TypeDec::Variant(variant) => {
                let case_names: Vec<CaseNameRef<'_>> =
                    variant.cases().iter().map(VariantCase::case_name).collect();
                errors.check_cases(
                    type_name,
                    case_names.iter().copied().zip(members.iter().map(constant)),
                )?;
                errors.check_cases(
                    type_name,
                    case_names.into_iter().zip(members.iter().map(member)),
                )
            }
            TypeDec::Service(_) => errors.check_calls(
                type_name,
                self.calls(type_dec.type_dec)
                    .into_iter()
                    .map(|call: CCall<'_>| (call.name, call.member))
                    .chain(self.sub_services(type_dec.type_dec).into_iter().map(
                        |sub_service: &SubService| {
                            let ident: &str = CGenerator::LANGUAGE.call_name(sub_service);
                            (sub_service.call_name(), ident.to_string())
                        },
                    )),
            ),
        }
    }
}
