//! Reading `.desktop` files after the Desktop Entry Specification: the
//! `[Desktop Entry]` group, the string escapes of values and the quoting and
//! field codes of `Exec`. Shared by the launcher catalogue and autostart.
//! Nothing here runs a shell; `Exec` becomes an argument vector.

/// The keys of the first `[Desktop Entry]` group. Values are trimmed and
/// unescaped (`\s`, `\n`, `\t`, `\r`, `\\`); a key given twice keeps its
/// first value.
#[derive(Debug, Default)]
pub struct DesktopEntry {
    keys: Vec<(String, String)>,
}

/// One argument of a parsed `Exec` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecArg {
    Literal(String),
    /// Where `%f`, `%F`, `%u` or `%U` stood; holds the code's letter.
    Files(char),
}

impl DesktopEntry {
    pub fn parse(raw: &str) -> Self {
        let mut entry = Self::default();
        let mut in_entry = false;
        for line in raw.lines() {
            let line = line.trim();
            if line.starts_with('[') && line.ends_with(']') {
                if in_entry {
                    break;
                }
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if !in_entry || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if entry.get(key).is_none() {
                entry.keys.push((key.to_owned(), unescape(value.trim())));
            }
        }
        entry
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.keys
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// A non-empty value of `key`.
    pub fn non_empty(&self, key: &str) -> Option<&str> {
        self.get(key).filter(|v| !v.is_empty())
    }

    /// The non-empty value of `key` for the first of `locales` that has
    /// one (`Name[de_DE]`, `Name[de]`), else the plain `key`.
    pub fn localized(&self, key: &str, locales: &[String]) -> Option<&str> {
        locales
            .iter()
            .find_map(|locale| self.non_empty(&format!("{key}[{locale}]")))
            .or_else(|| self.non_empty(key))
    }

    pub fn is_true(&self, key: &str) -> bool {
        self.get(key)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }

    /// `Exec`, split and with its field codes expanded: `%i` from `Icon`,
    /// `%c` from `Name`, `%k` from `location` (the file's path).
    pub fn exec(&self, location: Option<&str>) -> Result<Vec<ExecArg>, &'static str> {
        let exec = self.non_empty("Exec").ok_or("missing-exec")?;
        let fields = Fields {
            icon: self.non_empty("Icon"),
            name: self.non_empty("Name"),
            location,
        };
        expand_exec(exec, &fields)
    }
}

/// The locale keys to look for, best first, after the desktop entry spec:
/// `lang_COUNTRY@MODIFIER`, `lang_COUNTRY`, `lang@MODIFIER`, `lang`. The
/// encoding (`.UTF-8`) is dropped; `C` and `POSIX` have none.
pub fn locale_keys(locale: &str) -> Vec<String> {
    let (rest, modifier) = match locale.split_once('@') {
        Some((rest, modifier)) => (rest, Some(modifier)),
        None => (locale, None),
    };
    let rest = rest.split('.').next().unwrap_or("");
    let (lang, country) = match rest.split_once('_') {
        Some((lang, country)) => (lang, Some(country)),
        None => (rest, None),
    };
    if lang.is_empty() || lang == "C" || lang == "POSIX" {
        return Vec::new();
    }
    let mut keys = Vec::new();
    if let (Some(country), Some(modifier)) = (country, modifier) {
        keys.push(format!("{lang}_{country}@{modifier}"));
    }
    if let Some(country) = country {
        keys.push(format!("{lang}_{country}"));
    }
    if let Some(modifier) = modifier {
        keys.push(format!("{lang}@{modifier}"));
    }
    keys.push(lang.to_string());
    keys
}

/// The plain argument vector of `args`, without the file placeholders.
pub fn launch_argv(args: &[ExecArg]) -> Vec<String> {
    args.iter()
        .filter_map(|arg| match arg {
            ExecArg::Literal(s) => Some(s.clone()),
            ExecArg::Files(_) => None,
        })
        .collect()
}

/// The string escapes of the spec; unknown sequences stay as they are.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Splits an (already unescaped) `Exec` value into arguments. Only double
/// quotes quote; inside them a backslash escapes `"`, `` ` ``, `$` and `\`.
/// An unterminated quote makes the line invalid.
fn split_exec(exec: &str) -> Result<Vec<String>, &'static str> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_arg = false;
    let mut in_quotes = false;
    let mut chars = exec.chars();
    while let Some(ch) = chars.next() {
        if in_quotes {
            match ch {
                '"' => in_quotes = false,
                '\\' => match chars.next() {
                    Some(c @ ('"' | '`' | '$' | '\\')) => current.push(c),
                    Some(c) => {
                        current.push('\\');
                        current.push(c);
                    }
                    None => return Err("invalid-exec-quoting"),
                },
                _ => current.push(ch),
            }
            continue;
        }
        match ch {
            ' ' | '\t' => {
                if in_arg {
                    args.push(std::mem::take(&mut current));
                    in_arg = false;
                }
            }
            '"' => {
                in_quotes = true;
                in_arg = true;
            }
            _ => {
                current.push(ch);
                in_arg = true;
            }
        }
    }
    if in_quotes {
        return Err("invalid-exec-quoting");
    }
    if in_arg {
        args.push(current);
    }
    Ok(args)
}

struct Fields<'a> {
    icon: Option<&'a str>,
    name: Option<&'a str>,
    location: Option<&'a str>,
}

const DEPRECATED_CODES: &[char] = &['d', 'D', 'n', 'N', 'v', 'm'];
const FILE_CODES: &[char] = &['f', 'F', 'u', 'U'];

fn is_field_code(c: char) -> bool {
    FILE_CODES.contains(&c) || DEPRECATED_CODES.contains(&c) || matches!(c, 'i' | 'c' | 'k')
}

fn expand_exec(exec: &str, fields: &Fields) -> Result<Vec<ExecArg>, &'static str> {
    let mut out = Vec::new();
    for arg in split_exec(exec)? {
        let mut code = arg.strip_prefix('%').and_then(|rest| {
            let mut rest = rest.chars();
            rest.next().filter(|_| rest.next().is_none())
        });
        if code == Some('%') {
            code = None;
        }
        match code {
            Some(c) if FILE_CODES.contains(&c) => out.push(ExecArg::Files(c)),
            Some('i') => {
                if let Some(icon) = fields.icon {
                    out.push(ExecArg::Literal("--icon".into()));
                    out.push(ExecArg::Literal(icon.into()));
                }
            }
            Some('c') => out.extend(fields.name.map(|n| ExecArg::Literal(n.into()))),
            Some('k') => out.extend(fields.location.map(|p| ExecArg::Literal(p.into()))),
            Some(c) if DEPRECATED_CODES.contains(&c) => {}
            _ => out.extend(literal_arg(&arg).map(ExecArg::Literal)),
        }
    }
    Ok(out)
}

/// `%%` becomes `%`; an argument with a field code inside it (`--file=%f`)
/// has nothing to fill it and is dropped. A `%` before any other character
/// stays literal.
fn literal_arg(arg: &str) -> Option<String> {
    let mut out = String::with_capacity(arg.len());
    let mut chars = arg.chars();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some(c) if is_field_code(c) => return None,
            Some(c) => {
                out.push('%');
                out.push(c);
            }
            None => out.push('%'),
        }
    }
    Some(out)
}

#[cfg(test)]
#[path = "desktop_entry_tests.rs"]
mod tests;
