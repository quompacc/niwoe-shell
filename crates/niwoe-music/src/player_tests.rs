use super::*;
use crate::library::tests::song;

fn songs(n: u32) -> Vec<Arc<Song>> {
    (0..n)
        .map(|i| song(&format!("/m/{i}.mp3"), "T", "A", "B", i))
        .collect()
}

/// A player whose commands land in the receiver instead of mpv.
fn player(shuffle: bool) -> (Player, mpsc::Receiver<String>) {
    let (out, _) = channel::channel();
    let (lines, sent) = mpsc::channel();
    let mut p = Player::new(out, 80, shuffle);
    let idle = Command::new("true").spawn().unwrap();
    p.mpv = Some((idle, lines));
    (p, sent)
}

/// What mpv's playlist would be after the commands.
fn playlist(sent: &mpsc::Receiver<String>, before: Vec<String>, at: usize) -> Vec<String> {
    let mut list = before;
    for line in sent.try_iter() {
        let command = &serde_json::from_str::<Value>(&line).unwrap()["command"];
        match command[0].as_str().unwrap() {
            "stop" => list.clear(),
            "playlist-clear" => list = vec![list[at].clone()],
            "loadfile" => {
                let path = command[1].as_str().unwrap().to_owned();
                match command[2].as_str().unwrap() {
                    "append" => list.push(path),
                    _ => list.insert(command[3].as_u64().unwrap() as usize, path),
                }
            }
            _ => {}
        }
    }
    list
}

fn paths(p: &Player) -> Vec<String> {
    let path = |s: &Arc<Song>| s.path.to_string_lossy().into_owned();
    p.queue.iter().map(path).collect()
}

fn property(name: &str, data: Value) -> Said {
    Said::Line(json!({"event": "property-change", "name": name, "data": data}))
}

#[test]
fn mpv_holds_the_same_queue_as_we_do() {
    let (mut p, sent) = player(false);
    p.play(songs(5), 2);
    let list = playlist(&sent, Vec::new(), 0);
    assert_eq!(list, paths(&p));
    assert_eq!(p.at, Some(2));

    p.enqueue(vec![song("/m/neu.mp3", "N", "A", "B", 1)], false);
    let list = playlist(&sent, list, 2);
    assert_eq!(list, paths(&p));
    assert_eq!(list[3], "/m/neu.mp3");

    p.set_shuffle(true);
    let list = playlist(&sent, list, 2);
    assert_eq!(list, paths(&p));
    assert_eq!((p.at, list[0].as_str()), (Some(0), "/m/2.mp3"));

    p.set_shuffle(false);
    let list = playlist(&sent, list, 0);
    assert_eq!(list, paths(&p));
    assert_eq!((p.at, list[2].as_str()), (Some(2), "/m/2.mp3"));
}

#[test]
fn shuffled_playing_starts_with_the_chosen_song() {
    let (mut p, _sent) = player(true);
    p.play(songs(30), 7);
    assert_eq!(p.song().unwrap().path, Path::new("/m/7.mp3"));
    let mut all = paths(&p);
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 30);
}

#[test]
fn the_time_runs_only_while_it_plays() {
    let (mut p, _sent) = player(false);
    p.play(songs(2), 0);
    assert!(!p.runs(), "still loading");
    p.said(Said::Line(json!({"request_id": ASK_TIME, "data": 12.5})));
    assert!(p.runs() && p.time() >= 12.5);
    assert_eq!(p.said(property("pause", json!(true))), Change::Redraw);
    assert!(!p.runs() && p.time() >= 12.5);
    // Still filling the playlist: not a place yet.
    assert_eq!(p.said(property("playlist-pos", json!(1))), Change::Nothing);
    p.said(Said::Line(json!({"request_id": ASK_PLACE, "data": 0})));
    assert_eq!(p.said(property("playlist-pos", json!(1))), Change::Song);
    assert_eq!((p.time(), p.length), (0.0, 201.0));
    // The end of the queue.
    assert_eq!(p.said(property("playlist-pos", json!(-1))), Change::Song);
    assert!(p.song().is_none());
}

#[test]
fn a_folder_that_is_gone_stops_the_queue() {
    let (mut p, sent) = player(false);
    p.play(songs(9), 0);
    let _ = sent.try_iter().count();
    let failed = || Said::Line(json!({"event": "end-file", "reason": "error"}));
    for _ in 0..MAX_FAILED {
        assert_eq!(p.said(failed()), Change::Failed);
    }
    assert!(sent.try_iter().any(|l| l.contains("stop")));
}

/// Needs mpv: `cargo test -p niwoe-music -- --ignored`.
#[test]
#[ignore]
fn mpv_answers() {
    let (out, heard) = std::sync::mpsc::channel();
    let (send, source) = channel::channel();
    let mut p = Player::new(send, 0, false);
    std::thread::spawn(move || {
        while let Ok(said) = source.recv() {
            let _ = out.send(said);
        }
    });
    let file = std::env::var("NIWOE_MUSIC_FILE").expect("a file");
    p.play(vec![song(&file, "T", "A", "B", 1)], 0);
    let until = Instant::now() + std::time::Duration::from_secs(10);
    while !p.runs() && Instant::now() < until {
        if let Ok(said) = heard.recv_timeout(std::time::Duration::from_secs(1)) {
            p.said(said);
        }
    }
    assert!(p.runs());
}
