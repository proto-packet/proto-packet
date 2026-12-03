use crate::GenError;
use crate::rust::RustGenerator;
use custom_string::ValidationError;
use proto_packet_tree::{
    CallName, CaseName, Config, ConfigName, FieldName, ModNameRef, ModPath, Project, ServiceCall,
    TypeDec, TypeName, WithCallName, WithCaseName, WithConfig, WithFieldName, WithTypeName,
};

/// Validates a name of a kind. (ex: a type name)
type NameValidator = fn(&str) -> Result<&str, ValidationError>;

/// The config of an element, with the name of its member & the validator of its name.
type ElementConfig<'a> = (Option<&'a str>, &'a Config, NameValidator);

impl RustGenerator {
    //! Constants

    /// The config names of the generator.
    const CONFIG_NAMES: [&str; 1] = [Self::NAME_CONFIG];

    /// Validates a type name.
    const TYPE_NAME: NameValidator = TypeName::validate;

    /// Validates a field name.
    const FIELD_NAME: NameValidator = FieldName::validate;

    /// Validates a case name.
    const CASE_NAME: NameValidator = CaseName::validate;

    /// Validates a call name.
    const CALL_NAME: NameValidator = CallName::validate;
}

impl RustGenerator {
    //! Check Config

    /// Checks that each config of the `rust` mod in the linked `project` is known to the generator.
    ///
    /// # Note
    /// - A config of another mod is for another generator.
    /// - The `rust.name` config is a string with the rules of the name it replaces.
    pub(crate) fn check_config(&self, project: &Project) -> Result<(), GenError> {
        for (mod_path, schema_file) in project.schema_files() {
            for type_dec in schema_file.type_decs() {
                for (member_name, config, validator) in self.type_dec_config(type_dec) {
                    self.check_element_config(config, validator).map_err(
                        |(config_name, message): (ConfigName, Option<&'static str>)| {
                            let member_name: Option<String> = member_name.map(str::to_string);
                            self.config_error(mod_path, type_dec, member_name, config_name, message)
                        },
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Gets the config of the `type_dec` & of each of its members, with the validator of its name.
    fn type_dec_config<'a>(&self, type_dec: &'a TypeDec) -> Vec<ElementConfig<'a>> {
        let mut config: Vec<ElementConfig<'a>> = vec![(None, type_dec.config(), Self::TYPE_NAME)];
        match type_dec {
            TypeDec::Struct(structure) => {
                config.extend(self.members_config(
                    structure.fields(),
                    field_name,
                    Self::FIELD_NAME,
                ));
            }
            TypeDec::Message(message) => {
                config.extend(self.members_config(message.fields(), field_name, Self::FIELD_NAME));
            }
            TypeDec::Enum(enumeration) => {
                config.extend(self.members_config(enumeration.cases(), case_name, Self::CASE_NAME));
            }
            TypeDec::Variant(variant) => {
                config.extend(self.members_config(variant.cases(), case_name, Self::CASE_NAME));
            }
            TypeDec::Service(service) => {
                config.extend(self.members_config(service.calls(), call_name, Self::CALL_NAME));
            }
        }
        config
    }

    /// Gets the config of each of the `members`, with its `name` & the `validator` of its name.
    fn members_config<'a, M>(
        &self,
        members: &'a [M],
        name: fn(&M) -> &str,
        validator: NameValidator,
    ) -> Vec<ElementConfig<'a>>
    where
        M: WithConfig,
    {
        members
            .iter()
            .map(|member: &'a M| (Some(name(member)), member.config(), validator))
            .collect()
    }

    /// Checks the `rust` config of an element, where the `validator` validates its name.
    ///
    /// # Note
    /// - Fails with the first config name that isn't valid, & the rule its value breaks.
    /// - An unknown config name has no rule.
    fn check_element_config(
        &self,
        config: &Config,
        validator: NameValidator,
    ) -> Result<(), (ConfigName, Option<&'static str>)> {
        for (name, value) in config.iter() {
            if name
                .mod_name()
                .is_none_or(|mod_name: ModNameRef<'_>| mod_name != Self::CONFIG_MOD)
            {
                continue;
            }
            if !Self::CONFIG_NAMES.contains(&name.value()) {
                return Err((name.clone(), None));
            }
            let rust_name: &str = value
                .as_str()
                .ok_or_else(|| (name.clone(), Some("the value must be a string")))?;
            validator(rust_name)
                .map_err(|error: ValidationError| (name.clone(), Some(error.message())))?;
        }
        Ok(())
    }

    /// Creates the error of the config of the `type_dec` in the schema file with the `mod_path`.
    ///
    /// # Note
    /// - The config is of the member with the `member_name`, or of the type itself without one.
    /// - The `message` is the rule the value breaks. (an unknown config name has none)
    fn config_error(
        &self,
        mod_path: &ModPath,
        type_dec: &TypeDec,
        member_name: Option<String>,
        config_name: ConfigName,
        message: Option<&'static str>,
    ) -> GenError {
        let mod_path: ModPath = mod_path.clone();
        let type_name: TypeName = type_dec.type_name().into_owned();
        match message {
            None => GenError::UnknownConfig {
                language: Self::LANGUAGE,
                mod_path,
                type_name,
                member_name,
                config_name,
            },
            Some(message) => GenError::InvalidConfig {
                language: Self::LANGUAGE,
                mod_path,
                type_name,
                member_name,
                config_name,
                message,
            },
        }
    }
}

/// Gets the name of the `field`.
fn field_name<F>(field: &F) -> &str
where
    F: WithFieldName,
{
    field.field_name().value()
}

/// Gets the name of the `case`.
fn case_name<C>(case: &C) -> &str
where
    C: WithCaseName,
{
    case.case_name().value()
}

/// Gets the name of the `call`.
fn call_name(call: &ServiceCall) -> &str {
    call.call_name().value()
}
