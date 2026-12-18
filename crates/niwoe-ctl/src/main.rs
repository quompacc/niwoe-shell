//! `niwoe-ctl`: send one command to the running NIWOE shell.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        println!("{}", niwoe_ctl::USAGE);
        return ExitCode::SUCCESS;
    }
    let command = match niwoe_ctl::Command::parse(args.iter().map(String::as_str)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("niwoe-ctl: {error}\n\n{}", niwoe_ctl::USAGE);
            return ExitCode::from(2);
        }
    };
    match niwoe_ctl::send(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("niwoe-ctl: {error}");
            ExitCode::FAILURE
        }
    }
}
