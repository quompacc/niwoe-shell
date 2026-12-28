use super::*;

const STAMP: Stamp = Stamp {
    year: 2026,
    month: 12,
    day: 20,
    hour: 10,
    minute: 55,
    second: 2,
};

#[test]
fn patterns_expand_like_niri() {
    let home = Path::new("/home/nutzer");
    assert_eq!(
        expand(PHOTO_PATTERN, STAMP, home),
        PathBuf::from(
            "/home/nutzer/Bilder/Bildschirmfotos/Bildschirmfoto vom 2026-12-20 um 10-55-02.png"
        )
    );
    assert_eq!(
        expand("/tmp/a %% %q %", STAMP, home),
        PathBuf::from("/tmp/a % %q %")
    );
    assert!(expand(VIDEO_PATTERN, STAMP, home)
        .to_string_lossy()
        .ends_with("Videos/Bildschirmvideos/Bildschirmvideo vom 2026-12-20 um 10-55-02.mp4"));
}

#[test]
fn outcomes_survive_their_line() {
    let all = [
        Outcome::Photo {
            what: Start::Window,
            width: 936,
            height: 994,
            clipboard: true,
            path: PathBuf::from("/home/n/Bilder/Bildschirmfoto vom 2026-12-20 um 10-55-02.png"),
        },
        Outcome::Video {
            what: Start::Area,
            output: "DP-1".into(),
            region: Region {
                x: -1920,
                y: 214,
                w: 800,
                h: 450,
            },
            audio: true,
        },
        Outcome::Copied {
            what: Start::Window,
            width: 640,
            height: 480,
        },
        Outcome::Cancelled,
        Outcome::Failed("Kein Bild".into()),
    ];
    for outcome in all {
        assert_eq!(Outcome::parse(&outcome.line()), Some(outcome.clone()));
    }
}

#[test]
fn bad_lines_are_refused() {
    for line in [
        "",
        "photo area 1 2 1 relative/path.png",
        "photo pixel 1 2 1 /a.png",
        "video area DP-1 0 0 0 10 1",
        "video area DP-1 0 0 10",
        "something",
    ] {
        assert_eq!(Outcome::parse(line), None, "{line}");
    }
}

#[test]
fn the_recorder_gets_region_or_output_and_sound_on_request() {
    let file = Path::new("/home/n/Videos/Bildschirmvideos/v.mp4");
    let region = Region {
        x: 520,
        y: 214,
        w: 800,
        h: 450,
    };
    let args = recorder_args(Start::Area, "DP-1", region, false, Encoder::Processor, file);
    assert_eq!(
        args,
        [
            "-g",
            "520,214 800x450",
            "-D",
            "-r",
            "30",
            "-c",
            "libx264",
            "-p",
            "preset=veryfast",
            "-p",
            "crf=23",
            "-x",
            "yuv420p",
            "-y",
            "-f",
            "/home/n/Videos/Bildschirmvideos/v.mp4"
        ]
    );
    let args = recorder_args(Start::Screen, "DP-1", region, true, Encoder::Nvidia, file);
    assert_eq!(&args[..2], ["-o", "DP-1"]);
    assert!(args.windows(2).any(|w| w == ["-r", "60"]));
    assert!(args.windows(2).any(|w| w == ["-c", "h264_nvenc"]));
    assert!(args.contains(&"--audio=@DEFAULT_MONITOR@".to_string()));
    assert!(args.windows(2).any(|w| w == ["-C", "aac"]));
    assert!(!args.contains(&"-g".to_string()));
}
