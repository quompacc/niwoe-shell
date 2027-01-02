//! `niwoe-ctl`: send one command to the running NIWOE shell.

use std::process::ExitCode;

fn main() -> ExitCode {
    niwoe_i18n::init(None);
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        println!("{}", niwoe_ctl::usage());
        return ExitCode::SUCCESS;
    }
    if let Some(step) = niwoe_ctl::brightness_step(&args) {
        return change_brightness(step);
    }
    let command = match niwoe_ctl::Command::parse(args.iter().map(String::as_str)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("niwoe-ctl: {error}\n\n{}", niwoe_ctl::usage());
            return ExitCode::from(2);
        }
    };
    match niwoe_ctl::send(&command) {
        Ok(()) => ExitCode::SUCCESS,
        // Without the shell, Print still takes photos: the tool runs on its
        // own (no notice, no video, which the shell would own).
        Err(error)
            if matches!(command, niwoe_ctl::Command::Screenshot(_))
                && error.starts_with(niwoe_i18n::tr(niwoe_ctl::NOT_REACHABLE)) =>
        {
            eprintln!("niwoe-ctl: {error}; Werkzeug ohne Shell");
            let niwoe_ctl::Command::Screenshot(what) = command else {
                return ExitCode::FAILURE;
            };
            use std::os::unix::process::CommandExt;
            let error = std::process::Command::new("niwoe-screenshot")
                .args(["--start", what.word(), "--standalone"])
                .exec();
            eprintln!("niwoe-ctl: niwoe-screenshot: {error}");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("niwoe-ctl: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Done here, so that the keys work without a shell too; a running one then
/// shows it.
fn change_brightness(step: Result<niwoe_ctl::backlight::Step, String>) -> ExitCode {
    let step = match step {
        Ok(step) => step,
        Err(error) => {
            eprintln!("niwoe-ctl: {error}");
            return ExitCode::from(2);
        }
    };
    let Some(percent) = niwoe_ctl::backlight::step(step) else {
        let error = niwoe_i18n::t!("No screen with adjustable brightness");
        eprintln!("niwoe-ctl: {error}");
        return ExitCode::FAILURE;
    };
    // It is set; without a shell there is only nobody to show it.
    let _ = niwoe_ctl::send(&niwoe_ctl::Command::BrightnessIs(percent));
    ExitCode::SUCCESS
}
