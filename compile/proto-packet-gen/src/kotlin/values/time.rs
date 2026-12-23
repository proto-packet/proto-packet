use crate::kotlin::KotlinFile;
use proto_packet_tree::{TimeType, TypeTag};

/// A time type, which is a runtime type that holds its stored number.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum KotlinTime {
    Date,
    Nanotime,
    Microtime,
    Millitime,
    Duration,
    TimeOfDay,
}

impl KotlinTime {
    //! Construction

    /// Gets the time of the `type_tag`, if it is a time type.
    pub(crate) fn of(type_tag: &TypeTag) -> Option<Self> {
        match type_tag {
            TypeTag::Time(time) => Some(match time {
                TimeType::Date => Self::Date,
                TimeType::Nanotime => Self::Nanotime,
                TimeType::Microtime => Self::Microtime,
                TimeType::Millitime => Self::Millitime,
                TimeType::Duration => Self::Duration,
                TimeType::TimeOfDay => Self::TimeOfDay,
            }),
            _ => None,
        }
    }
}

impl KotlinTime {
    //! Types

    /// Gets the name of the runtime type.
    pub(crate) const fn class(self) -> &'static str {
        match self {
            Self::Date => "Date",
            Self::Nanotime => "Nanotime",
            Self::Microtime => "Microtime",
            Self::Millitime => "Millitime",
            Self::Duration => "Duration",
            Self::TimeOfDay => "TimeOfDay",
        }
    }

    /// Gets the runtime type.
    pub(crate) fn kotlin_type(self, file: &KotlinFile) -> String {
        file.rt(format!("types.{}", self.class()).as_str())
    }

    /// Gets the property of the stored number of a value.
    pub(crate) const fn number(self) -> &'static str {
        match self {
            Self::Date => "days",
            Self::Microtime => "micros",
            Self::Millitime => "millis",
            Self::Nanotime | Self::Duration | Self::TimeOfDay => "nanos",
        }
    }

    /// Gets the size of a value.
    pub(crate) const fn size(self) -> usize {
        match self {
            Self::Date => 4,
            _ => 8,
        }
    }

    /// Gets the name of the codec in `Scalars`.
    pub(crate) const fn codec_name(self) -> &'static str {
        match self {
            Self::Date => "DATE",
            Self::Nanotime => "NANOTIME",
            Self::Microtime => "MICROTIME",
            Self::Millitime => "MILLITIME",
            Self::Duration => "DURATION",
            Self::TimeOfDay => "TIME_OF_DAY",
        }
    }
}

impl KotlinTime {
    //! Encoding

    /// Gets the statement that writes the `value` to the `writer`.
    pub(crate) fn write(self, writer: &str, value: &str) -> String {
        match self {
            Self::Date => format!("{writer}.writeInt({value}.days)"),
            _ => format!("{writer}.writeLong({value}.{})", self.number()),
        }
    }

    /// Gets the expression that reads a value at the `offset` of the `bytes`.
    pub(crate) fn read(self, file: &KotlinFile, bytes: &str, offset: &str) -> String {
        let read: &str = match self {
            Self::Date => "u32",
            Self::TimeOfDay => "timeOfDay",
            _ => "u64",
        };
        format!(
            "{}({}.{read}({bytes}, {offset}))",
            self.kotlin_type(file),
            file.rt("codec.Read")
        )
    }
}

impl KotlinTime {
    //! JSON

    /// Gets the statement that writes the JSON of the `value` to the `writer`.
    ///
    /// # Note
    /// - A date and a time of day are their text, and any other time is its number as text.
    pub(crate) fn write_json(self, writer: &str, value: &str) -> String {
        match self {
            Self::Date | Self::TimeOfDay => format!("{writer}.value({value}.toString())"),
            _ => format!("{writer}.value({value}.{}.toString())", self.number()),
        }
    }

    /// Gets the expression that reads a value from the JSON of the `reader`.
    pub(crate) fn read_json(self, file: &KotlinFile, reader: &str) -> String {
        let read: &str = match self {
            Self::Date => "readDate",
            Self::TimeOfDay => "readTimeOfDay",
            _ => "readI64",
        };
        format!(
            "{}({}.{read}({reader}))",
            self.kotlin_type(file),
            file.rt("codec.Json")
        )
    }
}
