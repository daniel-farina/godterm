use crate::app_glowline::phase_of;
use crate::glowline::*;
use crate::pane::{Activity, PaneState};
use serde_json::Value;

fn tab(uid: u64, name: &str, phase: Phase) -> TabIn {
    TabIn {
        uid,
        name: name.into(),
        phase,
        harness: "claude".into(),
        open: None,
        detail: None,
        actions: vec![],
    }
}

fn parsed(lines: &[String]) -> Vec<Value> {
    lines
        .iter()
        .map(|l| serde_json::from_str(l).expect("each line is json"))
        .collect()
}

#[test]
fn glowline_phase_maps_only_real_tab_states() {
    let run = PaneState::Running;
    assert_eq!(
        phase_of(&run, Activity::Working, false, false, false),
        Phase::Working
    );
    assert_eq!(
        phase_of(&run, Activity::Permission, false, false, false),
        Phase::Needs
    );
    assert_eq!(
        phase_of(&run, Activity::Ready, false, false, false),
        Phase::Rest
    );
    assert_eq!(
        phase_of(&run, Activity::Ready, false, true, false),
        Phase::Working
    );
    assert_eq!(
        phase_of(&run, Activity::Starting, false, false, false),
        Phase::Rest
    );
    assert_eq!(
        phase_of(&run, Activity::Ready, false, false, true),
        Phase::Needs
    );
    assert_eq!(
        phase_of(&run, Activity::Working, true, false, false),
        Phase::Rest
    );
    assert_eq!(
        phase_of(
            &PaneState::Failed("no binary".into()),
            Activity::Exited,
            false,
            false,
            false
        ),
        Phase::Failed
    );
    assert_eq!(
        phase_of(
            &PaneState::Exited(Some(1)),
            Activity::Exited,
            false,
            false,
            false
        ),
        Phase::Failed
    );
    assert_eq!(
        phase_of(
            &PaneState::Exited(Some(0)),
            Activity::Exited,
            false,
            false,
            false
        ),
        Phase::Rest
    );
    assert_eq!(
        phase_of(
            &PaneState::Exited(None),
            Activity::Exited,
            false,
            false,
            false
        ),
        Phase::Rest
    );
    assert_eq!(
        phase_of(&PaneState::Idle, Activity::Idle, false, false, false),
        Phase::Rest
    );
}

#[test]
fn glowline_working_and_needs_tabs_become_pills_and_the_most_urgent_strip() {
    let mut t = Tracker::default();
    let d = t.observe(&[tab(1, "docs", Phase::Rest)], 0);
    assert_eq!(d, Desired::default());

    let d = t.observe(
        &[tab(1, "docs", Phase::Working), tab(2, "api", Phase::Rest)],
        100,
    );
    assert_eq!(d.strip, "working");
    assert_eq!(d.pills.len(), 1);
    assert_eq!(
        (
            d.pills[0].id.as_str(),
            d.pills[0].kind,
            d.pills[0].text.as_str()
        ),
        ("t1", "working", "docs")
    );

    let d = t.observe(
        &[tab(1, "docs", Phase::Working), tab(2, "api", Phase::Needs)],
        200,
    );
    assert_eq!(d.strip, "needs");
    assert_eq!(d.pills[0].id, "t2");
    assert_eq!(d.pills[0].kind, "needs");
    assert_eq!(d.pills[0].text, "api needs you");
    assert_eq!(d.pills[1].id, "t1");
}

#[test]
fn glowline_a_finished_tab_shows_done_briefly_and_only_after_real_work() {
    let mut t = Tracker::default();
    t.observe(&[tab(1, "docs", Phase::Working)], 0);
    let d = t.observe(&[tab(1, "docs", Phase::Rest)], MIN_WORK_MS - 1);
    assert_eq!(d, Desired::default());

    t.observe(&[tab(1, "docs", Phase::Working)], 10_000);
    let d = t.observe(&[tab(1, "docs", Phase::Rest)], 20_000);
    assert_eq!(d.strip, "done");
    assert_eq!(d.pills[0].kind, "done");
    assert_eq!(d.pills[0].text, "docs finished");
    assert_eq!(d.pills[0].ttl, DONE_MS / 1000);

    let d = t.observe(&[tab(1, "docs", Phase::Rest)], 20_000 + DONE_MS - 1);
    assert_eq!(d.strip, "done");
    let d = t.observe(&[tab(1, "docs", Phase::Rest)], 20_000 + DONE_MS);
    assert_eq!(d, Desired::default());
}

#[test]
fn glowline_approval_after_work_is_not_a_finish_and_new_work_drops_the_done_pill() {
    let mut t = Tracker::default();
    t.observe(&[tab(1, "docs", Phase::Working)], 0);
    let d = t.observe(&[tab(1, "docs", Phase::Needs)], 30_000);
    assert_eq!(d.strip, "needs");
    let d = t.observe(&[tab(1, "docs", Phase::Rest)], 31_000);
    assert_eq!(d, Desired::default());

    t.observe(&[tab(1, "docs", Phase::Working)], 40_000);
    let d = t.observe(&[tab(1, "docs", Phase::Rest)], 50_000);
    assert_eq!(d.strip, "done");
    let d = t.observe(&[tab(1, "docs", Phase::Working)], 51_000);
    assert_eq!(d.strip, "working");
    assert_eq!(d.pills[0].kind, "working");
}

#[test]
fn glowline_a_failure_is_shown_for_a_while_but_not_for_a_tab_first_seen_failed() {
    let mut t = Tracker::default();
    let d = t.observe(&[tab(1, "old", Phase::Failed)], 0);
    assert_eq!(d, Desired::default());

    t.observe(
        &[tab(1, "old", Phase::Failed), tab(2, "api", Phase::Working)],
        10,
    );
    let d = t.observe(
        &[tab(1, "old", Phase::Failed), tab(2, "api", Phase::Failed)],
        1_000,
    );
    assert_eq!(d.strip, "blocked");
    assert_eq!(d.pills.len(), 1);
    assert_eq!(d.pills[0].kind, "blocked");
    assert_eq!(d.pills[0].text, "api failed");
    let d = t.observe(
        &[tab(1, "old", Phase::Failed), tab(2, "api", Phase::Failed)],
        1_000 + FAIL_MS,
    );
    assert_eq!(d, Desired::default());
}

#[test]
fn glowline_pills_are_capped_with_a_count_of_the_rest_and_closed_tabs_are_forgotten() {
    let mut t = Tracker::default();
    let many: Vec<TabIn> = (1..=9)
        .map(|i| tab(i, &format!("tab{i}"), Phase::Working))
        .collect();
    let d = t.observe(&many, 0);
    assert_eq!(d.pills.len(), MAX_PILLS + 1);
    let last = d.pills.last().unwrap();
    assert_eq!(
        (last.id.as_str(), last.kind, last.text.as_str()),
        ("more", "info", "+3")
    );

    let d = t.observe(&many[..2], 10);
    assert_eq!(d.pills.len(), 2);
    let d = t.observe(&[], 20);
    assert_eq!(d, Desired::default());
}

#[test]
fn glowline_names_are_single_line_and_short() {
    let mut t = Tracker::default();
    let long = "a very long tab name that keeps going and going\nsecond line";
    let d = t.observe(&[tab(1, long, Phase::Working)], 0);
    let text = &d.pills[0].text;
    assert!(text.chars().count() <= 28, "{text}");
    assert!(text.ends_with("..."));
    assert!(!text.contains('\n'));
}

#[test]
fn glowline_diff_sends_only_what_changed() {
    let mut t = Tracker::default();
    let a = t.observe(
        &[
            tab(1, "docs", Phase::Working),
            tab(2, "api", Phase::Working),
        ],
        0,
    );
    assert!(diff(&a, &a).is_empty());

    let b = t.observe(
        &[tab(1, "docs", Phase::Working), tab(2, "api", Phase::Needs)],
        10,
    );
    let lines = parsed(&diff(&a, &b));
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["op"], "pill");
    assert_eq!(lines[0]["id"], "t2");
    assert_eq!(lines[0]["kind"], "needs");
    assert_eq!(lines[0]["zone"], "center");
    assert_eq!(lines[0]["source"], "godterm");
    assert_eq!(lines[1]["op"], "strip");
    assert_eq!(lines[1]["effect"], "needs");

    let c = t.observe(&[tab(1, "docs", Phase::Working)], 20);
    let lines = parsed(&diff(&b, &c));
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["op"], "pill_rm");
    assert_eq!(lines[0]["id"], "t2");
    assert_eq!(lines[1]["effect"], "working");
}

#[test]
fn glowline_full_state_starts_with_a_clear() {
    let mut t = Tracker::default();
    let a = t.observe(&[tab(1, "docs", Phase::Working)], 0);
    let lines = parsed(&full(&a));
    assert_eq!(lines[0]["op"], "clear");
    assert_eq!(lines[1]["op"], "pill");
    assert_eq!(lines[2]["op"], "strip");
    assert_eq!(parsed(&full(&Desired::default())).len(), 1);
}

#[test]
fn glowline_lines_carry_only_names_and_states() {
    let mut t = Tracker::default();
    let a = t.observe(&[tab(7, "quote \" and \\ slash", Phase::Needs)], 0);
    for l in parsed(&full(&a)) {
        let keys: Vec<&str> = l.as_object().unwrap().keys().map(String::as_str).collect();
        for k in keys {
            assert!(
                [
                    "op",
                    "source",
                    "id",
                    "kind",
                    "text",
                    "zone",
                    "ttl",
                    "effect",
                    "label",
                    "icon",
                    "open",
                    "detail",
                    "ephemeral",
                    "actions",
                ]
                .contains(&k),
                "unexpected field {k}"
            );
        }
    }
}

#[test]
fn glowline_pills_include_provider_icons_labels_and_actions() {
    let mut t = Tracker::default();
    let mut tb = tab(42, "hyper", Phase::Working);
    tb.harness = "grok".into();
    tb.open = Some("http://127.0.0.1:7878/?tab=t42".into());
    tb.detail = Some("Checking Slack channels".into());
    tb.actions = vec![PillAction {
        title: "Open tab".into(),
        open: Some("http://127.0.0.1:7878/?tab=t42".into()),
        post: None,
    }];
    let a = t.observe(&[tb], 0);
    let lines = parsed(&full(&a));
    let pill = lines.iter().find(|l| l["op"] == "pill").unwrap();
    assert_eq!(pill["label"], "hyper");
    assert_eq!(pill["icon"], "bolt.fill");
    assert_eq!(pill["ephemeral"], true);
    assert_eq!(pill["open"], "http://127.0.0.1:7878/?tab=t42");
    assert_eq!(pill["detail"], "Checking Slack channels");
    assert_eq!(pill["actions"][0]["title"], "Open tab");
}

#[test]
fn glowline_socket_path_prefers_the_override() {
    use std::path::PathBuf;
    assert_eq!(
        socket_path(Some("/x/g.sock".into()), Some(PathBuf::from("/home/u"))),
        Some(PathBuf::from("/x/g.sock"))
    );
    assert_eq!(
        socket_path(Some("".into()), Some(PathBuf::from("/home/u"))),
        Some(PathBuf::from(
            "/home/u/Library/Application Support/Glowline/glowline.sock"
        ))
    );
    assert_eq!(socket_path(None, None), None);
    if std::env::var_os("GLOWLINE_SOCK").is_none() {
        assert_eq!(default_socket(), None);
    }
}

#[cfg(unix)]
mod wire {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixListener;
    use std::path::Path;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::Duration;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("gt-gl-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn serve(path: &Path) -> Receiver<Value> {
        let listener = UnixListener::bind(path).expect("bind the test socket");
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let Ok(conn) = conn else { break };
                for line in BufReader::new(conn).lines() {
                    let Ok(line) = line else { break };
                    if tx
                        .send(serde_json::from_str(&line).expect("json line"))
                        .is_err()
                    {
                        return;
                    }
                }
            }
        });
        rx
    }

    fn next(rx: &Receiver<Value>) -> Value {
        rx.recv_timeout(Duration::from_secs(10))
            .expect("a line from the client")
    }

    fn quiet(rx: &Receiver<Value>) -> bool {
        rx.recv_timeout(Duration::from_millis(400)).is_err()
    }

    #[test]
    fn glowline_sender_writes_full_state_then_diffs_then_clears() {
        let dir = scratch("a");
        let path = dir.join("g.sock");
        let rx = serve(&path);
        let mut t = Tracker::default();
        let client = Client::start(path.clone());

        let a = t.observe(&[tab(1, "docs", Phase::Working)], 0);
        client.send(a.clone());
        assert_eq!(next(&rx)["op"], "clear");
        let p = next(&rx);
        assert_eq!(
            (p["op"].as_str(), p["id"].as_str(), p["text"].as_str()),
            (Some("pill"), Some("t1"), Some("docs"))
        );
        assert_eq!(next(&rx)["effect"], "working");

        client.send(a);
        assert!(quiet(&rx));

        let b = t.observe(&[tab(1, "docs", Phase::Needs)], 10);
        client.send(b);
        let p = next(&rx);
        assert_eq!(
            (p["op"].as_str(), p["kind"].as_str()),
            (Some("pill"), Some("needs"))
        );
        assert_eq!(next(&rx)["effect"], "needs");

        client.shutdown();
        assert_eq!(next(&rx)["op"], "clear");
    }

    #[test]
    fn glowline_sender_is_silent_without_a_socket_and_catches_up_when_it_appears() {
        let dir = scratch("b");
        let path = dir.join("late.sock");
        let mut t = Tracker::default();
        let client = Client::start(path.clone());
        client.send(t.observe(&[tab(3, "api", Phase::Working)], 0));
        std::thread::sleep(Duration::from_millis(200));

        let rx = serve(&path);
        assert_eq!(next(&rx)["op"], "clear");
        assert_eq!(next(&rx)["id"], "t3");
        assert_eq!(next(&rx)["effect"], "working");
        client.shutdown();
    }

    #[test]
    fn glowline_sender_sends_everything_again_to_a_restarted_app() {
        let dir = scratch("c");
        let path = dir.join("re.sock");
        let rx = serve(&path);
        let mut t = Tracker::default();
        let client = Client::start(path.clone());
        client.send(t.observe(&[tab(1, "docs", Phase::Working)], 0));
        for _ in 0..3 {
            next(&rx);
        }
        std::fs::remove_file(&path).unwrap();
        let second = dir.join("re2.sock");
        let rx2 = serve(&second);
        std::fs::rename(&second, &path).unwrap();
        assert_eq!(next(&rx2)["op"], "clear");
        assert_eq!(next(&rx2)["id"], "t1");
        assert_eq!(next(&rx2)["effect"], "working");
        client.shutdown();
    }

    #[test]
    fn glowline_shutdown_does_not_hang_without_a_socket() {
        let dir = scratch("d");
        let client = Client::start(dir.join("none.sock"));
        let at = std::time::Instant::now();
        client.shutdown();
        assert!(at.elapsed() < Duration::from_secs(2));
    }
}
