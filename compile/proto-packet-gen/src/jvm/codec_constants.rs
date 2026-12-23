use std::cell::RefCell;

/// A codec that is created once, in a constant of a generated type.
#[derive(Clone, Debug)]
pub(crate) struct CodecConstant {
    /// The name of the constant.
    pub(crate) name: String,

    /// The type of the constant.
    pub(crate) type_name: String,

    /// The expression that creates the codec.
    pub(crate) init: String,
}

/// The codec constants of a generated type.
#[derive(Debug, Default)]
pub(crate) struct CodecConstants {
    constants: RefCell<Vec<CodecConstant>>,

    /// The suffix of the names, if it isn't `CODEC`. (ex: `VIEWER`)
    suffix: Option<&'static str>,
}

impl CodecConstants {
    //! Construction

    /// Creates the constants of another kind than codecs, whose names have the `suffix`.
    pub(crate) fn with_suffix(suffix: &'static str) -> Self {
        Self {
            constants: RefCell::default(),
            suffix: Some(suffix),
        }
    }
}

impl CodecConstants {
    //! Constants

    /// Gets the name of the constant that holds the codec created by the `init`.
    ///
    /// # Note
    /// - A new constant is named after the `hint`. (ex: `POINTS_CODEC`)
    pub(crate) fn add(&self, hint: &str, type_name: String, init: String) -> String {
        let suffix: &str = self.suffix.unwrap_or("CODEC");
        let mut constants: std::cell::RefMut<'_, Vec<CodecConstant>> = self.constants.borrow_mut();
        if let Some(constant) = constants.iter().find(|c: &&CodecConstant| c.init == init) {
            return constant.name.clone();
        }
        let mut name: String = format!("{hint}_{suffix}");
        if constants.iter().any(|c: &CodecConstant| c.name == name) {
            name = format!("{hint}_{suffix}_{}", constants.len());
        }
        constants.push(CodecConstant {
            name: name.clone(),
            type_name,
            init,
        });
        name
    }

    /// Checks if a constant has the `name`.
    pub(crate) fn contains(&self, name: &str) -> bool {
        self.constants
            .borrow()
            .iter()
            .any(|constant: &CodecConstant| constant.name == name)
    }

    /// Gets the constants.
    pub(crate) fn constants(&self) -> Vec<CodecConstant> {
        self.constants.borrow().clone()
    }
}
