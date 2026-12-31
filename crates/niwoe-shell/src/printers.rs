use niwoe_i18n::t;
use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::time::Duration;

/// For old printers, which do not say what they can do.
pub(crate) const WITH_DRIVER: &str = "system-config-printer";

mod queue;
mod trouble;
pub(crate) use queue::{remove, set_up};
pub(crate) use trouble::Trouble;

/// lpstat answers at once unless cupsd or a remote server hangs.
const LPSTAT_TIMEOUT: Duration = Duration::from_secs(3);
/// `lpstat -e` listens about a second for printers in the network.
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(6);
/// The first job for a network printer also asks it what it can do.
const PRINT_TIMEOUT: Duration = Duration::from_secs(30);
/// How often and how long to look whether a test page went out.
const TEST_LOOKS: u32 = 8;
const TEST_LOOK: Duration = Duration::from_secs(1);
/// CUPS's own test page.
const TEST_PAGE: &str = "/usr/share/cups/data/testprint";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PrinterSnapshot {
    pub(crate) service: PrinterServiceState,
    pub(crate) default_printer: Option<String>,
    pub(crate) list_available: bool,
    pub(crate) default_available: bool,
    pub(crate) printers: Vec<PrinterInfo>,
    pub(crate) job_count: Option<usize>,
    /// The program for printers with a driver is there.
    pub(crate) with_driver: bool,
    pub(crate) notice: PrinterNotice,
}

/// What the last button press on the page came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum PrinterNotice {
    #[default]
    None,
    TestSending,
    TestSent,
    /// With what the printing system said, if it said something.
    TestFailed(String),
    DefaultFailed,
    /// A printer is being set up or taken away.
    Working,
    SetUpFailed,
    RemoveFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrinterServiceState {
    Running,
    Stopped,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PrinterInfo {
    pub(crate) name: String,
    pub(crate) enabled: bool,
    pub(crate) accepting: Option<bool>,
    pub(crate) status: String,
    pub(crate) is_default: bool,
    pub(crate) job_count: Option<usize>,
    /// Why it does not print, or soon will not.
    pub(crate) trouble: Trouble,
    /// Found in the network and not set up here, with its address.
    pub(crate) found: Option<String>,
}

impl PrinterInfo {
    /// CUPS writes "Brother_DCP_L3550CDW_series"; people read spaces.
    pub(crate) fn label(&self) -> String {
        self.name.replace('_', " ")
    }
}

impl PrinterSnapshot {
    /// Nothing read yet; the Settings page reads the real state on open.
    pub(crate) fn unknown() -> Self {
        Self {
            service: PrinterServiceState::Unavailable,
            default_printer: None,
            list_available: false,
            default_available: false,
            printers: Vec::new(),
            job_count: None,
            with_driver: false,
            notice: PrinterNotice::None,
        }
    }

    pub(crate) fn poll() -> Self {
        let scheduler = run_lpstat(&["-r"]);
        let service = match scheduler {
            Some(CommandOutput {
                success: true,
                stdout,
                ..
            }) if stdout.to_ascii_lowercase().contains("scheduler is running") => {
                PrinterServiceState::Running
            }
            Some(CommandOutput { stdout, .. })
                if stdout
                    .to_ascii_lowercase()
                    .contains("scheduler is not running") =>
            {
                PrinterServiceState::Stopped
            }
            Some(_) => PrinterServiceState::Unavailable,
            None => PrinterServiceState::Unavailable,
        };

        if service != PrinterServiceState::Running {
            return Self {
                service,
                default_printer: None,
                list_available: false,
                default_available: false,
                printers: Vec::new(),
                job_count: None,
                with_driver: false,
                notice: PrinterNotice::None,
            };
        }

        let printer_output = run_lpstat(&["-l", "-p"])
            .filter(|out| out.success || out.no_queues)
            .map(|out| out.stdout);
        let default_output = run_lpstat(&["-d"])
            .filter(|out| out.success)
            .map(|out| out.stdout);
        let accepting_output = run_lpstat(&["-a"])
            .filter(|out| out.success)
            .map(|out| out.stdout);
        let jobs_output = run_lpstat(&["-o"])
            .filter(|out| out.success)
            .map(|out| out.stdout);

        let discovered = run_lpstat_for(&["-l", "-e"], DISCOVERY_TIMEOUT)
            .filter(|out| out.success)
            .map(|out| out.stdout);

        let mut snapshot = snapshot_from_reads(
            service,
            printer_output.as_deref(),
            default_output.as_deref(),
            accepting_output.as_deref(),
            jobs_output.as_deref(),
        );
        snapshot.with_driver = niwoe_app_catalog::is_executable_available(WITH_DRIVER);
        snapshot.add_discovered(discovered.as_deref().unwrap_or_default());
        snapshot
    }

    /// Append the network printers of `lpstat -l -e` that have no queue.
    fn add_discovered(&mut self, listing: &str) {
        for line in listing.lines() {
            let mut fields = line.split_whitespace();
            let (Some(name), Some("network"), Some(_), Some(uri)) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            if self.printers.iter().any(|printer| printer.name == name) {
                continue;
            }
            self.printers.push(PrinterInfo {
                name: name.to_string(),
                enabled: true,
                accepting: None,
                status: String::new(),
                is_default: false,
                job_count: None,
                trouble: Trouble::default(),
                found: Some(uri.to_string()),
            });
        }
        // A name left over from a printer that is not set up is no default.
        let there = |name: &str| self.set_up().any(|p| p.name == name);
        if !self.default_printer.as_deref().is_some_and(there) {
            self.default_printer = None;
        }
        self.sort();
    }

    /// The printers of this computer, without those only found.
    pub(crate) fn set_up(&self) -> impl Iterator<Item = &PrinterInfo> {
        self.printers
            .iter()
            .filter(|printer| printer.found.is_none())
    }

    /// Whether something is under way that another press would disturb.
    pub(crate) fn busy(&self) -> bool {
        matches!(
            self.notice,
            PrinterNotice::TestSending | PrinterNotice::Working
        )
    }

    fn sort(&mut self) {
        self.printers
            .sort_by_cached_key(|printer| (!printer.is_default, printer.name.to_ascii_lowercase()));
    }

    /// Show `index` as the default at once; the next reading confirms it.
    pub(crate) fn choose_default(&mut self, index: usize) -> Option<String> {
        let name = self.printers.get(index)?.name.clone();
        for printer in &mut self.printers {
            printer.is_default = printer.name == name;
        }
        self.default_printer = Some(name.clone());
        self.default_available = true;
        self.notice = PrinterNotice::None;
        Some(name)
    }
}

/// Make `name` the user's default printer. Not `lpoptions -d`: it reports
/// success but stores nothing for a printer without a queue (CUPS 2.4.20).
pub(crate) fn set_default(name: &str) -> PrinterNotice {
    let Some(home) = std::env::var_os("HOME") else {
        return PrinterNotice::DefaultFailed;
    };
    let path = std::path::Path::new(&home).join(".cups/lpoptions");
    let old = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            tracing::warn!("{}: {error}", path.display());
            return PrinterNotice::DefaultFailed;
        }
    };
    let new = with_default(&old, name);
    match niwoe_config::atomic_file::write_atomic(
        &path,
        new.as_bytes(),
        niwoe_config::atomic_file::MODE_SHARED,
    ) {
        Ok(()) => PrinterNotice::None,
        Err(error) => {
            tracing::warn!("{}: {error}", path.display());
            PrinterNotice::DefaultFailed
        }
    }
}

/// `lpoptions` text with `name` as the default. Each line is "Default" or
/// "Dest", the printer, then its saved options; the options all stay.
fn with_default(old: &str, name: &str) -> String {
    let mut chosen = format!("Default {name}");
    let mut others = String::new();
    for line in old.lines() {
        let mut parts = line.trim().splitn(3, char::is_whitespace);
        let kind = parts.next().unwrap_or_default();
        let printer = parts.next().unwrap_or_default();
        let options = parts.next().unwrap_or_default().trim();
        let entry = kind.eq_ignore_ascii_case("default") || kind.eq_ignore_ascii_case("dest");
        if entry && printer == name {
            if !options.is_empty() {
                chosen = format!("Default {name} {options}");
            }
        } else if entry && options.is_empty() {
            // A former default without options says nothing any more.
        } else if entry {
            others.push_str(&format!("Dest {printer} {options}\n"));
        } else if !line.trim().is_empty() {
            others.push_str(line);
            others.push('\n');
        }
    }
    format!("{chosen}\n{others}")
}

/// lp's message without the program's name before it.
fn failure_reason(said: &str) -> String {
    let line = said.lines().map(str::trim).find(|line| !line.is_empty());
    let line = line.unwrap_or_default();
    let line = line.strip_prefix("lp:").unwrap_or(line).trim();
    line.strip_prefix("Error -").unwrap_or(line).trim().into()
}

/// Send CUPS's test page to `name`.
pub(crate) fn print_test_page(name: &str) -> PrinterNotice {
    let mut command = Command::new("lp");
    command.args(["-d", name, "-t", t!("NIWOE test page"), TEST_PAGE]);
    match crate::process::output_with_timeout(&mut command, PRINT_TIMEOUT) {
        Some(output) if output.status.success() => {
            wait_for_job(name);
            PrinterNotice::TestSent
        }
        Some(output) => {
            let said = String::from_utf8_lossy(&output.stderr);
            tracing::warn!("lp: {}", said.trim());
            PrinterNotice::TestFailed(failure_reason(&said))
        }
        None => PrinterNotice::TestFailed(t!("the printer does not answer").into()),
    }
}

/// A moment for the job to reach the printer: only then it says that paper
/// is missing. The list read next has the reason.
fn wait_for_job(name: &str) {
    for _ in 0..TEST_LOOKS {
        std::thread::sleep(TEST_LOOK);
        let jobs = run_lpstat(&["-o", name]);
        if jobs.is_none_or(|out| out.stdout.trim().is_empty()) {
            return;
        }
    }
}

fn snapshot_from_reads(
    service: PrinterServiceState,
    printers: Option<&str>,
    default: Option<&str>,
    accepting: Option<&str>,
    jobs: Option<&str>,
) -> PrinterSnapshot {
    let mut snapshot = parse_snapshot(
        service,
        printers.unwrap_or_default(),
        default.unwrap_or_default(),
        accepting.unwrap_or_default(),
        jobs.unwrap_or_default(),
    );
    snapshot.list_available = printers.is_some();
    snapshot.default_available = default.is_some();
    if jobs.is_none() {
        snapshot.job_count = None;
        for printer in &mut snapshot.printers {
            printer.job_count = None;
        }
    }
    snapshot
}

pub(crate) fn parse_snapshot(
    service: PrinterServiceState,
    printers: &str,
    default_printer: &str,
    accepting: &str,
    jobs: &str,
) -> PrinterSnapshot {
    let default_name = parse_default_printer(default_printer);
    let accepting_by_name = parse_accepting(accepting);
    let jobs_by_name = parse_jobs(jobs);
    let mut troubles = trouble::parse(printers);

    let rows: Vec<PrinterInfo> = printers
        .lines()
        .filter_map(|line| {
            let mut printer =
                parse_printer_line(line, &default_name, &accepting_by_name, &jobs_by_name)?;
            printer.trouble = troubles.remove(&printer.name).unwrap_or_default();
            Some(printer)
        })
        .collect();

    let job_count = jobs_by_name.values().sum();
    let mut snapshot = PrinterSnapshot {
        service,
        default_printer: default_name,
        list_available: true,
        default_available: true,
        printers: rows,
        job_count: Some(job_count),
        with_driver: false,
        notice: PrinterNotice::None,
    };
    snapshot.sort();
    snapshot
}

fn parse_printer_line(
    line: &str,
    default_name: &Option<String>,
    accepting_by_name: &HashMap<String, bool>,
    jobs_by_name: &HashMap<String, usize>,
) -> Option<PrinterInfo> {
    // The details of the long list are indented.
    let rest = line.strip_prefix("printer ")?;
    let mut parts = rest.splitn(2, ' ');
    let name = parts.next()?.trim();
    if name.is_empty() {
        return None;
    }
    let status_tail = parts.next().unwrap_or("").trim();
    let enabled = !status_tail.to_ascii_lowercase().starts_with("disabled");
    let status = status_tail
        .split_once(". ")
        .map(|(first, _)| first)
        .unwrap_or(status_tail)
        .trim()
        .trim_end_matches('.')
        .to_string();
    let jobs = *jobs_by_name.get(name).unwrap_or(&0);
    Some(PrinterInfo {
        name: name.to_string(),
        enabled,
        accepting: accepting_by_name.get(name).copied(),
        status,
        is_default: default_name.as_deref() == Some(name),
        job_count: Some(jobs),
        trouble: Trouble::default(),
        found: None,
    })
}

fn parse_default_printer(output: &str) -> Option<String> {
    for line in output.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("system default destination: ") {
            let name = name.trim();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn parse_accepting(output: &str) -> HashMap<String, bool> {
    let mut map = HashMap::new();
    for line in output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let mut fields = line.split_whitespace();
        let Some(name) = fields.next() else { continue };
        let Some(state) = fields.next() else { continue };
        map.insert(name.to_string(), state == "accepting");
    }
    map
}

fn parse_jobs(output: &str) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    let mut seen_jobs = HashSet::new();
    for line in output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let Some(job_id) = line.split_whitespace().next() else {
            continue;
        };
        if !seen_jobs.insert(job_id.to_string()) {
            continue;
        }
        let Some((name, _id)) = job_id.rsplit_once('-') else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        *map.entry(name.to_string()).or_insert(0) += 1;
    }
    map
}

#[derive(Debug)]
struct CommandOutput {
    success: bool,
    /// lpstat calls it an error when no queue is set up; the list is empty.
    no_queues: bool,
    stdout: String,
}

fn is_no_queues(stderr: &[u8]) -> bool {
    String::from_utf8_lossy(stderr).contains("No destinations added")
}

fn run_lpstat(args: &[&str]) -> Option<CommandOutput> {
    run_lpstat_for(args, LPSTAT_TIMEOUT)
}

fn run_lpstat_for(args: &[&str], timeout: Duration) -> Option<CommandOutput> {
    let mut command = Command::new("lpstat");
    command.env("LC_ALL", "C").args(args);
    let output = crate::process::output_with_timeout(&mut command, timeout)?;
    Some(CommandOutput {
        success: output.status.success(),
        no_queues: is_no_queues(&output.stderr),
        stdout: String::from_utf8(output.stdout).ok()?,
    })
}

#[cfg(test)]
mod tests;
