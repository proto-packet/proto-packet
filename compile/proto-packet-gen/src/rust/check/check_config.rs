use crate::GenError;
use crate::rust::RustGenerator;
use custom_string::ValidationError;
use proto_packet_tree::{
    CallName, CaseName, Config, ConfigName, FieldName, ModNameRef, ModPath, Project, ServiceCall,
    TypeDec, TypeName, WithCallName, WithCaseName, WithConfig, WithFieldName, WithTypeName,
};

/// Validates a name of a kind. (ex: a type name)
type NameValidator = fn(&str) -> Result<(), &'static str>;

/// The config of an element, with the name of its member & the validator of its name.
type ElementConfig<'a> = (Option<String>, &'a Config, NameValidator);

impl RustGenerator {
    //! Constants

    /// The mod of the config names of the generator.
    const CONFIG_MOD: &str = "rust";

    /// The config names of the generator.
    const CONFIG_NAMES: [&str; 1] = [Self::NAME_CONFIG];

    /// Validates a type name.
    const TYPE_NAME: NameValidator = |name: &str| {
        TypeName::validate(name)
            .map(|_| ())
            .map_err(ValidationError::message)
    };

    /// Validates a field name.
    const FIELD_NAME: NameValidator = |name: &str| {
        FieldName::validate(name)
            .map(|_| ())
            .map_err(ValidationError::message)
    };

    /// Validates a case name.
    const CASE_NAME: NameValidator = |name: &str| {
        CaseName::validate(name)
            .map(|_| ())
            .map_err(ValidationError::message)
    };

    /// Validates a call name.
    const CALL_NAME: NameValidator = |name: &str| {
        CallName::validate(name)
            .map(|_| ())
            .map_err(ValidationError::message)
    };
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
            TypeDec::Struct(structure) => config.extend(self.fields_config(structure.fields())),
            TypeDec::Message(message) => config.extend(self.fields_config(message.fields())),
            TypeDec::Enum(enumeration) => config.extend(self.cases_config(enumeration.cases())),
            TypeDec::Variant(variant) => config.extend(self.cases_config(variant.cases())),
            TypeDec::Service(service) => config.extend(self.calls_config(service.calls())),
        }
        config
    }

    /// Gets the config of each of the `fields`.
    fn fields_config<'a, F>(&self, fields: &'a [F]) -> Vec<ElementConfig<'a>>
    where
        F: WithConfig + WithFieldName,
    {
        fields
            .iter()
            .map(|field: &F| {
                (
                    Some(field.field_name().to_string()),
                    field.config(),
                    Self::FIELD_NAME,
                )
            })
            .collect()
    }

    /// Gets the config of each of the `cases`.
    fn cases_config<'a, C>(&self, cases: &'a [C]) -> Vec<ElementConfig<'a>>
    where
        C: WithCaseName + WithConfig,
    {
        cases
            .iter()
            .map(|case: &C| {
                (
                    Some(case.case_name().to_string()),
                    case.config(),
                    Self::CASE_NAME,
                )
            })
            .collect()
    }

    /// Gets the config of each of the `calls`.
    fn calls_config<'a>(&self, calls: &'a [ServiceCall]) -> Vec<ElementConfig<'a>> {
        calls
            .iter()
            .map(|call: &ServiceCall| {
                (
                    Some(call.call_name().to_string()),
                    call.config(),
                    Self::CALL_NAME,
                )
            })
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
                .ok_or((name.clone(), Some("the value must be a string")))?;
            validator(rust_name).map_err(|message: &'static str| (name.clone(), Some(message)))?;
        }
        Ok(())
    }

    /// Creates the error of the config of the `type_dec` in the schema file with the `mod_path`.
    ///
    /// # Note
    /// - The config is of the member with the `member_name`, or of the type itself without one.
    /// - The `message` is the rule the value breaks, which an unknown config name doesn't have.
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
