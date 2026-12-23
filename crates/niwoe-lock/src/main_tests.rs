use super::*;

// Baut einen echten us-Keymap-State, damit handle_key die Keysyms
// genau wie zur Laufzeit auflöst (Keycode = evdev + 8).
fn us_keymap_state() -> xkb::State {
    let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap =
        xkb::Keymap::new_from_names(&ctx, "", "", "us", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
            .expect("compile us keymap (needs xkb data installed)");
    xkb::State::new(&keymap)
}

fn test_state() -> AppState {
    AppState {
        running: true,
        compositor: None,
        shm: None,
        scales: Default::default(),
        seat: None,
        keyboard: None,
        lock_manager: None,
        lock: None,
        session_locked: false,
        finished: false,
        refused: false,
        pending_outputs: Vec::new(),
        lock_surfaces: Vec::new(),
        xkb_ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        xkb_state: Some(us_keymap_state()),
        password: password::new(),
        username: "tester".to_string(),
        status: LockStatus::Idle,
        auth_rx: None,
        auth_wake: Wake::new().unwrap(),
        style: scene::Style::from_theme(&niwoe_config::ThemeConfig::default()),
        text_percent: 100,
        source: backdrop::Source::default(),
        clock: None,
        locked_since: String::new(),
        caps_lock: false,
        layout: String::new(),
        link: None,
        power: String::new(),
    }
}

#[test]
fn the_user_comes_from_the_user_id_not_from_the_environment() {
    assert_eq!(user_name(0).as_deref(), Some("root"));
    let mine = user_name(unsafe { libc::getuid() });
    assert!(mine.is_some_and(|name| !name.is_empty()));
}

// evdev-Keycodes; handle_key addiert intern +8 auf den X/xkb-Keycode.
const KEY_ESC: u32 = 1;
const KEY_BACKSPACE: u32 = 14;
const KEY_ENTER: u32 = 28;
const KEY_A: u32 = 30;
const KEY_S: u32 = 31;
const KEY_D: u32 = 32;

#[test]
fn typing_appends_characters() {
    let mut state = test_state();
    handle_key(&mut state, KEY_A);
    handle_key(&mut state, KEY_S);
    handle_key(&mut state, KEY_D);
    assert_eq!(state.password.as_str(), "asd");
}

#[test]
fn backspace_removes_one_ascii_char() {
    let mut state = test_state();
    state.password = Zeroizing::new("abc".to_string());
    handle_key(&mut state, KEY_BACKSPACE);
    assert_eq!(state.password.as_str(), "ab");
}

#[test]
fn backspace_removes_one_full_utf8_char() {
    let mut state = test_state();
    // "a" + U+00E9 (e-acute, 2 bytes): backspace muss den ganzen
    // Codepoint entfernen, nicht nur ein Byte.
    // "a" + U+00E9 (e-acute) = bytes 0x61, 0xC3 0xA9 in UTF-8.
    let p = String::from_utf8(vec![0x61, 0xc3, 0xa9]).unwrap();
    state.password = Zeroizing::new(p);
    handle_key(&mut state, KEY_BACKSPACE);
    assert_eq!(state.password.as_str(), "a");
}

#[test]
fn backspace_on_empty_password_is_noop() {
    let mut state = test_state();
    handle_key(&mut state, KEY_BACKSPACE);
    assert_eq!(state.password.as_str(), "");
}

#[test]
fn escape_clears_password_and_resets_status() {
    let mut state = test_state();
    state.password = Zeroizing::new("secret".to_string());
    state.status = LockStatus::Failed;
    handle_key(&mut state, KEY_ESC);
    assert_eq!(state.password.as_str(), "");
    assert!(state.status == LockStatus::Idle);
}

#[test]
fn auth_in_progress_blocks_input() {
    let mut state = test_state();
    state.password = Zeroizing::new("ab".to_string());
    let (_tx, rx) = mpsc::channel();
    state.auth_rx = Some(rx);
    handle_key(&mut state, KEY_A);
    handle_key(&mut state, KEY_BACKSPACE);
    assert_eq!(state.password.as_str(), "ab");
}

#[test]
fn return_with_empty_password_does_not_start_auth() {
    let mut state = test_state();
    handle_key(&mut state, KEY_ENTER);
    assert!(state.auth_rx.is_none());
    assert!(state.status == LockStatus::Idle);
}

#[test]
fn return_before_the_session_is_locked_does_not_start_auth() {
    let mut state = test_state();
    handle_key(&mut state, KEY_A);
    handle_key(&mut state, KEY_ENTER);
    assert!(state.auth_rx.is_none());
    assert_eq!(state.password.as_str(), "a");
}

#[test]
fn typing_resets_failed_status_to_idle() {
    let mut state = test_state();
    state.status = LockStatus::Failed;
    handle_key(&mut state, KEY_A);
    assert!(state.status == LockStatus::Idle);
    assert_eq!(state.password.as_str(), "a");
}

#[test]
fn shortcuts_neither_type_nor_send() {
    const KEY_LEFTCTRL: u32 = 29;
    const KEY_LEFTALT: u32 = 56;
    const KEY_LEFTMETA: u32 = 125;
    for modifier in [KEY_LEFTCTRL, KEY_LEFTALT, KEY_LEFTMETA] {
        let mut state = test_state();
        state.session_locked = true;
        state.password = Zeroizing::new("ab".to_string());
        if let Some(xkb_state) = state.xkb_state.as_mut() {
            xkb_state.update_key(xkb::Keycode::new(modifier + 8), xkb::KeyDirection::Down);
        }
        handle_key(&mut state, KEY_D);
        handle_key(&mut state, KEY_BACKSPACE);
        handle_key(&mut state, KEY_ENTER);
        assert_eq!(state.password.as_str(), "ab", "modifier {modifier}");
        assert!(state.auth_rx.is_none(), "modifier {modifier}");
    }
}

#[test]
fn altgr_types_the_third_level() {
    const KEY_Q: u32 = 16;
    const KEY_RIGHTALT: u32 = 100;
    let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap =
        xkb::Keymap::new_from_names(&ctx, "", "", "de", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
            .expect("compile de keymap (needs xkb data installed)");
    let mut xkb_state = xkb::State::new(&keymap);
    xkb_state.update_key(xkb::Keycode::new(KEY_RIGHTALT + 8), xkb::KeyDirection::Down);
    let mut state = test_state();
    state.xkb_state = Some(xkb_state);
    handle_key(&mut state, KEY_Q);
    assert_eq!(state.password.as_str(), "@");
}

/// `NIWOE_LOCK_PREVIEW=out.png NIWOE_LOCK_WALLPAPER=pic.png` writes the lock
/// screen as it looks over that picture (niri takes no screenshot while
/// the session is locked). `NIWOE_LOCK_THEME=light` picks the mode.
#[test]
fn preview_png() {
    let Ok(out) = std::env::var("NIWOE_LOCK_PREVIEW") else {
        return;
    };
    niwoe_scene::fonts::load("Inter 11");
    let mut manager = niwoe_config::ThemeManager::new();
    if let Ok(name) = std::env::var("NIWOE_LOCK_THEME") {
        manager.set_theme(&name).unwrap();
    }
    let style = scene::Style::from_theme(&manager.current().config);
    let source = backdrop::Source {
        path: std::env::var("NIWOE_LOCK_WALLPAPER").ok(),
        ..backdrop::Source::default()
    };
    let (w, h) = (1280, 800);
    let mut bg = backdrop::render(&source, w, h, &style.palette).unwrap();
    let layout = scene::Layout::new(w, h);
    let (x, y, cw, ch) = layout.card;
    let cover = niwoe_tokens::glass_alpha(style.palette, backdrop::backdrop_in(&bg, x, y, cw, ch));
    scene::bake_shadow(&mut bg, &layout, &style);
    let states = [
        (0, LockStatus::Idle, false),
        (8, LockStatus::Idle, true),
        (0, LockStatus::Failed, false),
    ];
    for (i, (len, status, caps_lock)) in states.into_iter().enumerate() {
        let mut picture = Pixmap::new(w, h).unwrap();
        let scene = scene::Scene {
            time: "11:42",
            date: "Samstag, 19. Dezember",
            user: "eduard",
            since: "Gesperrt seit 11:30",
            password_len: len,
            status,
            caps_lock,
            layout: "Deutsch",
            link: Some(niwoe_sysfs::Link::Wired),
            power: "Netzbetrieb",
        };
        scene::paint(&mut picture.as_mut(), &bg, &style, &scene, cover);
        picture.save_png(format!("{out}.{i}.png")).unwrap();
    }
    println!("cover {cover}");
}
