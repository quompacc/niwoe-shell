use super::*;

fn lit(args: &[&str]) -> Vec<ExecArg> {
    args.iter().map(|a| ExecArg::Literal((*a).into())).collect()
}

fn exec(value: &str) -> Result<Vec<ExecArg>, &'static str> {
    DesktopEntry::parse(&format!("[Desktop Entry]\nExec={value}\n")).exec(None)
}

#[test]
fn keys_are_trimmed_around_the_equals_sign_and_the_first_value_wins() {
    let entry = DesktopEntry::parse("[Desktop Entry]\nName = A b \nName=Other\n  Exec  =x\n");
    assert_eq!(entry.get("Name"), Some("A b"));
    assert_eq!(entry.get("Exec"), Some("x"));
}

#[test]
fn only_the_first_desktop_entry_group_counts() {
    let entry = DesktopEntry::parse(
        "# comment\n[Desktop Entry]\nName=A\n[Desktop Action new]\nExec=action\nHidden=true\n[Desktop Entry]\nExec=second\n",
    );
    assert_eq!(entry.get("Name"), Some("A"));
    assert_eq!(entry.get("Exec"), None);
    assert!(!entry.is_true("Hidden"));
    let late = DesktopEntry::parse("[Other]\nName=X\n[Desktop Entry]\nName=Y\n");
    assert_eq!(late.get("Name"), Some("Y"));
}

#[test]
fn string_escapes_are_resolved_in_values() {
    let entry = DesktopEntry::parse("[Desktop Entry]\nName=a\\sb\\tc\\nd\\re\\\\f\\;g\n");
    assert_eq!(entry.get("Name"), Some("a b\tc\nd\re\\f\\;g"));
}

#[test]
fn the_string_escape_applies_before_exec_quoting() {
    // `\s` is a space, so it separates arguments outside quotes.
    assert_eq!(exec("a\\sb"), Ok(lit(&["a", "b"])));
    // Four backslashes in the file are one literal backslash in a quote.
    assert_eq!(exec("a \"x\\\\\\\\y\""), Ok(lit(&["a", "x\\y"])));
}

#[test]
fn only_double_quotes_quote() {
    assert_eq!(
        exec("app \"two words\" 'single quoted' plain\\ arg"),
        Ok(lit(&[
            "app",
            "two words",
            "'single",
            "quoted'",
            "plain\\",
            "arg"
        ]))
    );
    assert_eq!(exec("app \"\""), Ok(lit(&["app", ""])));
    assert_eq!(exec("app a\"b c\"d"), Ok(lit(&["app", "ab cd"])));
}

#[test]
fn backslash_inside_quotes_escapes_only_the_reserved_characters() {
    assert_eq!(
        exec(r#"app "\"q\" \`b\` \$v \\\\ \x""#),
        Ok(lit(&["app", "\"q\" `b` $v \\ \\x"]))
    );
}

#[test]
fn an_unterminated_quote_is_invalid() {
    assert_eq!(exec("app \"open"), Err("invalid-exec-quoting"));
}

#[test]
fn file_codes_are_placeholders_and_deprecated_codes_vanish() {
    assert_eq!(
        exec("app %U %d %D %n %N %v %m"),
        Ok(vec![ExecArg::Literal("app".into()), ExecArg::Files('U')])
    );
    for code in ['f', 'F', 'u'] {
        assert_eq!(
            exec(&format!("app %{code}")),
            Ok(vec![ExecArg::Literal("app".into()), ExecArg::Files(code)])
        );
    }
}

#[test]
fn icon_name_and_location_codes_are_filled() {
    let entry =
        DesktopEntry::parse("[Desktop Entry]\nName=My App\nIcon=my-icon\nExec=app %i %c %k\n");
    assert_eq!(
        entry.exec(Some("/a/b.desktop")),
        Ok(lit(&["app", "--icon", "my-icon", "My App", "/a/b.desktop"]))
    );
    // Without Icon or a known location they expand to nothing.
    let bare = DesktopEntry::parse("[Desktop Entry]\nName=N\nExec=app %i %k %c\n");
    assert_eq!(bare.exec(None), Ok(lit(&["app", "N"])));
}

#[test]
fn a_double_percent_is_a_literal_percent() {
    assert_eq!(
        exec("app %% 100%% %%f"),
        Ok(lit(&["app", "%", "100%", "%f"]))
    );
}

#[test]
fn a_field_code_inside_an_argument_drops_the_argument() {
    assert_eq!(
        exec("app --file=%f --name=%c keep %z 50%"),
        Ok(lit(&["app", "keep", "%z", "50%"]))
    );
}

#[test]
fn missing_exec_is_reported() {
    assert_eq!(
        DesktopEntry::parse("[Desktop Entry]\nName=X\n").exec(None),
        Err("missing-exec")
    );
}

#[test]
fn launch_argv_leaves_out_the_file_placeholders() {
    let args = exec("%f app %F x").unwrap();
    assert_eq!(launch_argv(&args), ["app", "x"]);
}

#[test]
fn locale_keys_follow_the_spec_order() {
    assert_eq!(
        crate::locale_keys("de_DE.UTF-8@euro"),
        ["de_DE@euro", "de_DE", "de@euro", "de"]
    );
    assert_eq!(crate::locale_keys("de_DE.UTF-8"), ["de_DE", "de"]);
    assert_eq!(crate::locale_keys("de"), ["de"]);
    assert!(crate::locale_keys("C.UTF-8").is_empty());
    assert!(crate::locale_keys("POSIX").is_empty());
    assert!(crate::locale_keys("").is_empty());
}

#[test]
fn names_and_keywords_come_in_the_users_language() {
    let raw = "[Desktop Entry]\nType=Application\nName=Image Viewer\n\
               Name[de]=Bildbetrachter\nGenericName=Viewer\nKeywords=Picture;\n\
               Keywords[de]=Bild;Foto;\nExec=loupe %U\n";
    let de = crate::locale_keys("de_DE.UTF-8");
    let app = crate::DesktopApp::parse_localized(raw, &de).unwrap();
    assert_eq!(app.name, "Bildbetrachter");
    assert_eq!(app.keywords, ["bild", "foto", "picture", "viewer", "loupe"]);
    let app = crate::DesktopApp::parse_localized(raw, &[]).unwrap();
    assert_eq!(app.name, "Image Viewer");
    assert_eq!(app.keywords, ["picture", "viewer", "loupe"]);
}
