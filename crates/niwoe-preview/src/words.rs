//! What the languages look like: comments, quotes, words of their own.

#[derive(Debug, PartialEq)]
pub struct Code {
    ends: &'static str,
    /// What the first line of a script names.
    runs: &'static str,
    pub comments: &'static [&'static str],
    pub block: (&'static str, &'static str),
    pub quotes: &'static str,
    /// Strings that may run over lines.
    pub long: &'static [(&'static str, &'static str)],
    /// `'a` is no string.
    pub lifetimes: bool,
    /// A string before a colon is a name.
    pub names: bool,
    words: &'static str,
}

const PLAIN: Code = Code {
    ends: "",
    runs: "",
    comments: &["//"],
    block: ("/*", "*/"),
    quotes: "\"'",
    long: &[],
    lifetimes: false,
    names: false,
    words: "",
};

static CODES: [Code; 14] = [
    Code {
        ends: "rs",
        lifetimes: true,
        words: "as async await break const continue crate dyn else enum extern fn for if impl in \
                let loop match mod move mut pub ref return self Self static struct super trait \
                type unsafe use where while",
        ..PLAIN
    },
    Code {
        ends: "c h cc cpp cxx hpp hh ino java kt cs swift scad",
        words: "abstract auto bool break case catch char class const continue default delete do \
                double else enum extends extern final float for fun func function if implements \
                import include int interface let long module namespace new override package \
                private protected public return short signed sizeof static struct super switch \
                template this throw try typedef union unsigned use using val var virtual void \
                volatile while",
        ..PLAIN
    },
    Code {
        ends: "js mjs cjs ts tsx jsx qml",
        runs: "node",
        long: &[("`", "`")],
        words: "async await break case catch class const continue default delete do else export \
                extends finally for from function if import in instanceof interface let new of \
                return static super switch this throw try type typeof var void while yield",
        ..PLAIN
    },
    Code {
        ends: "json jsonc webmanifest",
        quotes: "\"",
        names: true,
        ..PLAIN
    },
    Code {
        ends: "py pyw",
        runs: "python",
        comments: &["#"],
        block: ("", ""),
        long: &[("\"\"\"", "\"\"\""), ("'''", "'''")],
        words: "and as assert async await break class continue def del elif else except finally \
                for from global if import in is lambda nonlocal not or pass raise return try \
                while with yield match case self",
        ..PLAIN
    },
    Code {
        ends: "sh bash zsh fish profile bashrc zshrc bash_profile template",
        runs: "sh bash zsh dash fish",
        comments: &["#"],
        block: ("", ""),
        words: "case do done elif else esac exit export fi for function if in local readonly \
                return set shift source then trap unset until while",
        ..PLAIN
    },
    Code {
        ends: "css scss less",
        comments: &[],
        ..PLAIN
    },
    Code {
        ends: "lua",
        runs: "lua",
        comments: &["--"],
        block: ("--[[", "]]"),
        words: "and break do else elseif end for function goto if in local not or repeat return \
                then until while",
        ..PLAIN
    },
    Code {
        ends: "sql",
        comments: &["--"],
        words: "select from where and or not insert into values update set delete create table \
                drop alter join left right inner on group by order limit as null primary key \
                SELECT FROM WHERE AND OR NOT INSERT INTO VALUES UPDATE SET DELETE CREATE TABLE \
                DROP ALTER JOIN LEFT RIGHT INNER ON GROUP BY ORDER LIMIT AS NULL PRIMARY KEY",
        ..PLAIN
    },
    Code {
        ends: "go",
        long: &[("`", "`")],
        words: "break case chan const continue default defer else fallthrough for func go goto if \
                import interface map package range return select struct switch type var",
        ..PLAIN
    },
    Code {
        ends: "kdl",
        quotes: "\"",
        ..PLAIN
    },
    Code {
        ends: "mk makefile gnumakefile dockerfile containerfile cmake",
        comments: &["#"],
        block: ("", ""),
        words: "FROM RUN COPY ADD ENV ARG WORKDIR USER EXPOSE ENTRYPOINT CMD ifeq ifneq ifdef \
                ifndef else endif include define endef export",
        ..PLAIN
    },
    Code {
        ends: "rb pl pm r nim",
        runs: "ruby perl",
        comments: &["#"],
        block: ("", ""),
        words: "begin break class def do else elsif end ensure for foreach function if in local \
                module my next our package proc require rescue return sub then unless until use \
                while yield",
        ..PLAIN
    },
    Code {
        ends: "gcode nc ngc gco",
        comments: &[";"],
        block: ("(", ")"),
        quotes: "",
        ..PLAIN
    },
];

impl Code {
    pub fn is_word(&self, word: &str) -> bool {
        self.words.split_ascii_whitespace().any(|w| w == word)
    }
}

/// Words that are a value in every language.
pub fn is_value(word: &str) -> bool {
    matches!(
        word,
        "true" | "false" | "null" | "nil" | "None" | "True" | "False" | "undefined"
    )
}

pub fn by_end(end: &str) -> Option<&'static Code> {
    CODES
        .iter()
        .find(|c| c.ends.split(' ').any(|e| e == end && !e.is_empty()))
}

/// `#!/usr/bin/env python3`
pub fn by_first(line: &str) -> Option<&'static Code> {
    let line = line.strip_prefix("#!")?;
    let mut parts = line
        .split_ascii_whitespace()
        .filter(|p| !p.starts_with('-'));
    let mut name = parts.next()?.rsplit('/').next()?;
    if name == "env" {
        name = parts.next()?;
    }
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    CODES
        .iter()
        .find(|c| c.runs.split(' ').any(|r| r == name && !r.is_empty()))
}
