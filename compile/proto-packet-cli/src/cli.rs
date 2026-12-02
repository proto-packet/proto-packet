use crate::Command;
use clap::Parser;
use clerr::Report;

/// The ProtoPacket compiler.
#[must_use]
#[derive(Debug, Parser)]
#[command(name = "packet", version)]
pub struct Cli {
    #[command(subcommand)]
    command: Command,
}

impl Cli {
    //! Run

    /// Runs the command.
    pub fn run(&self) -> Result<(), Vec<Report>> {
        self.command.run()
    }
}

impl Cli {
    //! Print

    /// Prints the `reports` to the standard error, with colors only when it is a terminal.
    pub fn print_reports(&self, reports: &[Report]) {
        self.command.print_reports(reports);
    }
}
