mod common;
use common::Temp;
use serde_json::{Value, json};
use showrunner::{
    record::compare,
    room::{Filter, Kind, Room, Status},
};
use std::{fs, process::Command};

#[test]
fn partial() {
    let t = Temp::new();
    let r = Room::init(&t.0).unwrap();
    assert!(Room::init(&t.0).is_err());
    assert_eq!(r.status()["continuity"], Value::Null);
    let a = r
        .put(
            "kind='character'\nid='alex'\n[details]\nwants='privacy'",
            None,
        )
        .unwrap();
    assert!(
        a.put(
            "kind='relationship'\nid='pair'\nsource='alex'\ntarget='unknown'",
            None
        )
        .is_err()
    );
    assert!(a.put("kind='character'\nid='alex'", None).is_err());
    assert!(a.put("kind='item'\nid='../escape'", None).is_err());
    fs::write(
        t.0.join("development/pair.toml"),
        "kind='relationship'\nid='pair'\nsource='alex'\ntarget='unknown'",
    )
    .unwrap();
    assert!(Room::load(&t.0).unwrap().validate()[0].contains("unknown"));
    assert!(
        a.put("kind='note'\nid='question'\nstatus='open'", None)
            .unwrap_err()
            .message
            .contains("Stale")
    );
}
#[test]
fn independent_perceptions_and_constraints() {
    let t = Temp::sample();
    let r = Room::load(&t.0).unwrap();
    let m = r.matrix(Some("guest"));
    assert_ne!(
        m["guest"]["cook"][0]["details"]["private"],
        m["cook"]["guest"][0]["details"]["private"]
    );
    assert_eq!(
        r.search(&Filter {
            tag: Some("timing".into()),
            kind: Some(Kind::Item),
            text: Some("DETAIL".into()),
            ..Filter::default()
        })[0]
            .id,
        "another"
    );
    let b = r.context("counter", 32768).unwrap();
    assert!(b.omitted.is_empty());
    assert_eq!(b.markdown().matches("No explanatory voiceover").count(), 1);
    assert!(b.markdown().contains("**knowledge** None recorded."));
    assert!(b.markdown().contains("cook.md"));
    assert!(b.markdown().contains("Editorial observation"));
    assert_eq!(
        b.markdown(),
        Room::load(&t.0)
            .unwrap()
            .context("counter", 32768)
            .unwrap()
            .markdown()
    );
    let small = r.context("counter", 32).unwrap();
    assert!(small.bytes <= 32 && small.omitted[0].contains("constraints"));
    for id in ["spec", "guest", "explain", "teaser", "review"] {
        assert!(!r.context(id, 32000).unwrap().sections.is_empty())
    }
}
#[test]
fn no_future_knowledge() {
    let t = Temp::new();
    let r = Room::init(&t.0).unwrap();
    fs::write(t.0.join("Series.toml"),r#"schema=1
title="Test"
locations=["here"]
facts={ secret=true }
[[characters]]
id="x"
name="X"
location="here"
[[scenes]]
id="first"
episode="a"
at=1
location="here"
cast=["x"]
text="First."
events=[{id="learn",action={kind="learn",who="x",fact="secret"}},{id="share",action={kind="reveal",fact="secret"}}]
[[scenes]]
id="second"
episode="a"
at=2
location="here"
cast=["x"]
text="Second."
"#).unwrap();
    let r = r
        .put(
            "kind='character'\nid='x'\n[details]\nprivate='Suspicious'",
            None,
        )
        .unwrap()
        .put("kind='scene'\nid='first'\ncharacters=['x']", None)
        .unwrap()
        .put("kind='scene'\nid='second'\ncharacters=['x']", None)
        .unwrap();
    for id in ["first", "second"] {
        let b = r.context(id, 32000).unwrap();
        let find = |s: &str| {
            b.sections
                .iter()
                .find(|e| e.classification.starts_with(s))
                .unwrap()
                .content
                .clone()
        };
        assert_eq!(find("World")["secret"], true);
        assert_eq!(
            find("Character")["knowledge"].get("secret").is_some(),
            id == "second"
        );
        assert_eq!(
            find("Audience"),
            if id == "first" {
                json!([])
            } else {
                json!(["secret"])
            }
        );
        assert_eq!(find("Character")["beliefs"], json!({}));
    }
}
#[test]
fn editorial() {
    let t = Temp::sample();
    let r = Room::load(&t.0).unwrap();
    let a = r.capture().unwrap();
    let p = r.preview("quiet").unwrap();
    assert_eq!(p["before"], "Unspecified");
    assert!(r.put("kind='proposal'\nid='cheat'\nstatus='accepted'\ntarget='counter'\nchange={field='x',value='y'}",None).is_err());
    let q = r.promote("another", "alt", "guest", "voice").unwrap();
    let old = q.get("guest").unwrap().details.clone();
    let mut alt = q.get("alt").unwrap().clone();
    alt.status = Status::Rejected;
    let q = q
        .put(&toml::to_string(&alt).unwrap(), Some(q.revision()))
        .unwrap();
    assert_eq!(q.get("guest").unwrap().details, old);
    assert!(q.apply("alt", q.revision()).is_err());
    assert!(r.apply("quiet", r.revision()).is_err());
    let q = q.apply("quiet", q.revision()).unwrap();
    assert_eq!(q.get("counter").unwrap().details["delivery"], p["after"]);
    assert_eq!(q.get("quiet").unwrap().status, Status::Accepted);
    assert_eq!(q.capture().unwrap().manifest().id, a.manifest().id);
}
#[test]
fn development_order() {
    let t = Temp::new();
    let r = Room::init(&t.0)
        .unwrap()
        .put("kind='season'\nid='one'", None)
        .unwrap()
        .put("kind='episode'\nid='zero'\nnumber=0\nseason='one'", None)
        .unwrap()
        .put("kind='location'\nid='pier'", None)
        .unwrap()
        .put("kind='plot'\nid='arrival'\nepisode='zero'", None)
        .unwrap()
        .put(
            "kind='scene'\nid='boat'\nepisode='zero'\nlocation='pier'",
            None,
        )
        .unwrap()
        .put(
            "kind='beat'\nid='a'\nepisode='zero'\nscene='boat'\norder=5",
            None,
        )
        .unwrap()
        .put(
            "kind='beat'\nid='b'\nepisode='zero'\nplot='arrival'\nsetups=['a']\norder=10",
            None,
        )
        .unwrap();
    assert!(r.validate().is_empty());
    assert_eq!(r.status()["unwritten"], json!(["boat"]));
    assert!(
        r.put("kind='beat'\nid='a'\ndepends_on=['b']", Some(r.revision()))
            .unwrap_err()
            .message
            .contains("cycle")
    );
    let r = r.reorder("b", 1, r.revision()).unwrap();
    assert_eq!(r.outline("zero").unwrap()[1].id, "b");
    let r = r.draft("boat", "EXT. PIER - DAY\n", r.revision()).unwrap();
    assert!(r.status()["unwritten"].as_array().unwrap().is_empty());
    let input = format!(
        "schema=1\ntitle='Zero'\nlocations=['pier']\ncharacters=[]\n{}",
        r.fragment("boat", 42).unwrap()
    );
    fs::write(t.0.join("Series.toml"), input).unwrap();
    assert!(r.capture().unwrap().manifest().success);
}
#[test]
fn featured() {
    let t = Temp::sample();
    let r = Room::load(&t.0).unwrap();
    assert_eq!(r.get("spec").unwrap().title.as_deref(), Some("Timer test"));
    for id in ["cook", "guest"] {
        assert!(!r.body(id, "md").is_empty())
    }
    assert_eq!(
        r.outline("teaser")
            .unwrap()
            .iter()
            .filter(|e| e.kind == Kind::Beat)
            .count(),
        12
    );
    assert_eq!(
        r.search(&Filter {
            target: Some("counter".into()),
            kind: Some(Kind::Note),
            ..Filter::default()
        })
        .len(),
        5
    );
    let text = r.screenplay("counter").unwrap();
    assert!(text.ends_with("The timer stops.\n"));
    r.preview("quiet").unwrap();
    let a = r.capture().unwrap();
    assert!(a.manifest().success);
    assert_eq!(a.manifest().inputs.len(), 2);
    assert_eq!(a.artifacts()["teaser.fountain"].trim(), text.trim());
    r.persist("a", &a).unwrap();
    assert!(r.persist("a", &a).is_err());
    assert!(
        r.context("production:a", 32000)
            .unwrap()
            .markdown()
            .contains("Recorded final state")
    );
    let b = r.open("a").unwrap().reproduce().unwrap();
    assert_eq!(a.manifest().id, b.manifest().id);
    assert_eq!(compare(&a, &b).changes.len(), 0);
    assert_eq!(
        fs::read_to_string(t.0.join("development/counter.fountain")).unwrap(),
        text
    );
}
#[test]
fn interface() {
    let t = Temp::sample();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_showrunner"))
            .arg("-C")
            .arg(&t.0)
            .args(args)
            .output()
            .unwrap()
    };
    for cmd in [
        "develop status",
        "develop show guest",
        "develop list --kind note",
        "context counter",
        "workflow show break_episode",
        "develop outline teaser",
        "develop preview quiet",
        "check",
    ] {
        let mut args = cmd.split_whitespace().collect::<Vec<_>>();
        args.push("--json");
        let o = run(&args);
        assert!(o.status.success(), "{cmd}");
        serde_json::from_slice::<Value>(&o.stdout).unwrap();
    }
    assert!(run(&["develop", "--help"]).status.success());
    assert_eq!(run(&["context", "missing"]).status.code(), Some(1));
}
#[cfg(unix)]
#[test]
fn no_links() {
    use std::os::unix::fs::symlink;
    let t = Temp::sample();
    let outside = Temp::new();
    let r = Room::load(&t.0).unwrap();
    symlink(&outside.0, t.0.join("productions")).unwrap();
    assert!(r.persist("x", &r.capture().unwrap()).is_err());
    symlink(&outside.0, t.0.join("development/x.toml")).unwrap();
    assert!(Room::load(&t.0).is_err());
}
#[test]
fn parallel_writers() {
    let t = Temp::sample();
    let r = Room::load(&t.0).unwrap();
    let a = r.clone();
    let b = r.clone();
    let first = std::thread::spawn(move || a.reorder("turn-01", 44, a.revision()));
    let second = std::thread::spawn(move || b.reorder("turn-01", 88, b.revision()));
    let results = [first.join().unwrap(), second.join().unwrap()];
    assert_eq!(results.iter().filter(|v| v.is_ok()).count(), 1);
    assert!(
        results
            .iter()
            .any(|v| v.as_ref().is_err_and(|d| d.message.contains("Stale")))
    );
}
#[test]
fn trace_pages_and_archive_guards() {
    let t = Temp::sample();
    let r = Room::load(&t.0).unwrap();
    let a = r.capture().unwrap();
    r.persist("a", &a).unwrap();
    assert!(Room::init(&t.0.join("productions/a")).is_err());
    assert_eq!(
        r.trace_page("a", 1, 2).unwrap()["events"],
        json!(&a.trace()[1..3])
    );
    assert!(r.trace_page("a", 0, 101).is_err());
    fs::write(t.0.join("productions/a/trace/events.jsonl"), "").unwrap();
    assert!(r.trace_page("a", 0, 1).is_err());
}
