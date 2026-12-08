//! The arguments of the program.

/// The arguments of the program.
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct Args {
    pub is_quick: bool,
    pub runs: usize,
    pub json_path: Option<String>,
    pub only: Option<String>,
    pub report: Option<String>,
}

impl Args {
    //! Constants

    /// The datasets of the suite, which `--only` takes one of.
    pub const DATASETS: [&'static str; 7] =
        ["small", "log", "mesh", "order", "wide", "high", "pipeline"];

    /// The flags of the reports that run in place of the suite.
    pub const REPORTS: [&'static str; 5] = [
        "--build",
        "--sparse",
        "--compress",
        "--setters",
        "--experiments",
    ];
}

impl Args {
    //! Parse

    /// Parses the `args` of the program.
    ///
    /// # Errors
    /// Returns what is wrong with an argument.
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut parsed: Self = Self {
            is_quick: false,
            runs: 2,
            json_path: None,
            only: None,
            report: None,
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || -> Result<&String, String> {
                args.next().ok_or_else(|| format!("{arg} needs a value"))
            };
            match arg.as_str() {
                "--quick" => parsed.is_quick = true,
                "--runs" => parsed.runs = Self::parse_runs(value()?)?,
                "--json" => parsed.json_path = Some(value()?.clone()),
                "--only" => parsed.only = Some(Self::parse_dataset(value()?)?),
                report if Self::REPORTS.contains(&report) => {
                    parsed.report = Some(report.to_string());
                }
                _ => return Err(format!("unknown argument: {arg}")),
            }
        }
        Ok(parsed)
    }

    /// Parses the number of runs of the suite, which is at least one.
    fn parse_runs(value: &str) -> Result<usize, String> {
        match value.parse::<usize>() {
            Ok(runs) if runs > 0 => Ok(runs),
            _ => Err(format!("--runs needs a number of 1 or more: {value}")),
        }
    }

    /// Parses the name of a dataset.
    fn parse_dataset(value: &str) -> Result<String, String> {
        if Self::DATASETS.contains(&value) {
            Ok(value.to_string())
        } else {
            let datasets: String = Self::DATASETS.join(", ");
            Err(format!("unknown dataset: {value} (one of {datasets})"))
        }
    }
}
