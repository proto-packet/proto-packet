use clap::Parser;
use proto_packet_cli::Cli;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli: Cli = Cli::parse();
    match cli.run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reports) => {
            cli.print_reports(reports.as_slice());
            ExitCode::FAILURE
        }
    }
}
