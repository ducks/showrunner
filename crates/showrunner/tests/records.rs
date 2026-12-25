use serde_json::Value;
use showrunner::{record::*, *};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
const STORY: &str = include_str!("../../../fixtures/harbor/Series.toml");
const BODY: &str = include_str!("../../../fixtures/harbor/scenes/briefing.fountain");
const FAIL: &str = include_str!("../../../fixtures/failure/Series.toml");
const FLASHBACK: &str = include_str!("model.toml");
fn inputs(src: &str, body: &str) -> InputSnapshot {
    InputSnapshot::from_files(
        [
            ("Series.toml".into(), src.into()),
            ("scenes/briefing.fountain".into(), body.into()),
            (".env".into(), "ignored".into()),
        ]
        .into(),
        false,
    )
    .unwrap()
}
fn record(src: &str) -> Record {
    Record::capture(inputs(src, BODY), Options::default()).unwrap()
}
struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("records-{}-{name}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn path(&self, n: &str) -> PathBuf {
        self.0.join(n)
    }
    fn cli(&self, args: &[&str], code: i32) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_showrunner"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn data(&self, args: &[&str], code: i32) -> Value {
        let mut argv = vec!["--json"];
        argv.extend_from_slice(args);
        serde_json::from_str(&self.cli(&argv, code)).unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
fn project(dir: &Path, reverse: bool) {
    fs::create_dir_all(dir.join("scenes")).unwrap();
    let mut files = [
        ("Series.toml", STORY),
        ("scenes/briefing.fountain", BODY),
        (".env", "ignored"),
        ("unused.txt", "ignored"),
    ];
    if reverse {
        files.reverse()
    }
    for (path, data) in files {
        fs::write(dir.join(path), data).unwrap()
    }
}
#[test]
fn paths_order_and_deleted_sources() {
    let t = Temp::new("paths");
    for (dir, reverse) in [("a", false), ("b", true)] {
        project(&t.path(dir), reverse)
    }
    let snapshot = InputSnapshot::load(&t.path("a"), false).unwrap();
    assert_eq!(snapshot.files().len(), 2);
    fs::write(t.path("a/scenes/briefing.fountain"), "changed").unwrap();
    let a = Record::capture(snapshot, Options::default()).unwrap();
    let b = Record::from_project(&t.path("b"), false, Options::default()).unwrap();
    assert_eq!(json(a.manifest()), json(b.manifest()));
    assert_eq!(
        a.artifacts(),
        &render::artifacts(&compile(load(&t.path("b")).unwrap()).unwrap())
    );
    assert_ne!(
        a.manifest().input_digest,
        InputSnapshot::load(&t.path("a"), false).unwrap().digest()
    );
    a.write_to(&t.path("b/productions/run")).unwrap();
    assert_eq!(
        InputSnapshot::load(&t.path("b"), false).unwrap().digest(),
        a.inputs().digest()
    );
    fs::rename(t.path("b/productions/run"), t.path("archived")).unwrap();
    fs::remove_dir_all(t.path("a")).unwrap();
    fs::remove_dir_all(t.path("b")).unwrap();
    let old = Record::open(&t.path("archived")).unwrap();
    let new = old.reproduce().unwrap();
    assert!(!compare(&old, &new).different());
    assert_eq!(old.reproduction(&new).narrative_match, Some(true));
    assert!(old.write_to(&t.path("archived")).is_err());
    assert!(old.write_to(&t.path("archived/child")).is_err());
    assert_eq!(verify(&t.path("archived")).unwrap().id, a.manifest().id);
}
#[test]
fn history_matches_the_reducer_in_both_orders() {
    let r = record(STORY);
    r.verify().unwrap();
    let alex = CharacterId("alex".into());
    let m = CharacterId("morgan".into());
    let f = FactId("bridge-closed".into());
    let initial = r.state(Boundary::Initial).unwrap();
    assert!(initial.facts[&f]);
    assert!(initial.audience.is_empty());
    assert_eq!(initial.people[&m].beliefs[&f], Belief::No);
    assert!(!initial.people[&alex].knowledge.contains_key(&f));
    assert!(
        initial.people[&CharacterId("ines".into())]
            .knowledge
            .contains_key(&f)
    );
    for (i, e) in r.trace().iter().enumerate() {
        assert_eq!(e.sequence, i + 1)
    }
    let learned = r.state(Boundary::Sequence(6)).unwrap();
    assert_eq!(
        learned.people[&alex].knowledge[&f],
        Some(EventId("transmission".into()))
    );
    assert!(learned.audience.is_empty());
    assert!(
        r.state(Boundary::Before("meeting"))
            .unwrap()
            .audience
            .contains(&f)
    );
    assert_eq!(
        r.state(Boundary::Sequence(12)).unwrap(),
        r.state(Boundary::Sequence(13)).unwrap()
    );
    assert_eq!(
        r.state(Boundary::Sequence(14)).unwrap().people[&m].beliefs[&f],
        Belief::Suspect
    );
    assert!(
        !r.state(Boundary::Final).unwrap().people[&m]
            .knowledge
            .contains_key(&f)
    );
    assert!(r.state(Boundary::Sequence(0)).is_err());
    assert!(r.state(Boundary::Sequence(99)).is_err());
    let r = record(FLASHBACK);
    let p = parse(FLASHBACK).unwrap();
    for s in &p.scenes {
        for (after, cut) in [
            (false, Boundary::Before(&s.id.0)),
            (true, Boundary::After(&s.id.0)),
        ] {
            assert_eq!(
                replay(&p, Some((&s.id, after))).unwrap(),
                r.state(cut).unwrap()
            );
        }
    }
    assert_eq!(replay(&p, None).unwrap(), r.state(Boundary::Final).unwrap());
}
#[test]
fn failure_is_evidence() {
    let t = Temp::new("failure");
    for (n, src) in [
        ("broken", FAIL),
        ("syntax", "schema = ?"),
        (
            "duplicate",
            &STORY.replace("id = \"meeting\"", "id = \"radio\""),
        ),
    ] {
        let r = record(src);
        assert!(!r.manifest().success);
        assert!(r.artifacts().is_empty());
        assert!(r.state(Boundary::Final).is_err());
        assert_eq!(r.manifest().errors, 1);
        assert!(matches!(r.trace().last().unwrap().step, Step::Failed));
        r.write_to(&t.path(n)).unwrap();
        let reopened = Record::open(&t.path(n)).unwrap();
        assert_eq!(r.manifest().id, reopened.reproduce().unwrap().manifest().id);
    }
    let r = record(FAIL);
    assert_eq!(r.diagnostics()[0]["scene"], "meeting");
    assert_eq!(r.diagnostics()[0]["event"], "warning");
    assert!(
        r.trace()
            .iter()
            .any(|t| matches!(t.step, Step::Event { applied: false, .. }) && t.changes.is_empty())
    );
    let fixed = record(&FAIL.replace("stance=\"truth\"", "stance=\"guess\""));
    let d = compare(&r, &fixed);
    assert_eq!(d.narrative_match, None);
    assert!(
        d.changes
            .iter()
            .any(|v| v.category == "diagnostic" && v.change == "removed")
    );
    assert_eq!(d.first_divergence.unwrap().event.unwrap().0, "warning");
}
#[test]
fn tampering() {
    let t = Temp::new("tamper");
    let r = record(STORY);
    let dir = t.path("saved");
    r.write_to(&dir).unwrap();
    for name in [
        "manifest.json",
        "inputs/Series.toml",
        "inputs/scenes/briefing.fountain",
        "artifacts/production.json",
        "artifacts/index.html",
        "trace/events.jsonl",
        "trace/initial.json",
        "diagnostics.json",
    ] {
        let file = dir.join(name);
        let old = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        assert!(verify(&dir).is_err(), "missing {name}");
        fs::write(&file, "{}").unwrap();
        assert!(verify(&dir).is_err(), "modified {name}");
        fs::write(&file, &old).unwrap();
    }
    fs::write(dir.join("other"), "").unwrap();
    assert!(verify(&dir).unwrap_err().message.contains("Unexpected"));
    fs::remove_file(dir.join("other")).unwrap();
    let path = dir.join("manifest.json");
    let mut doc = serde_json::json!(r.manifest());
    doc["schema_version"] = 9.into();
    fs::write(&path, json(&doc)).unwrap();
    assert_eq!(verify(&dir).unwrap_err().code, "E0701");
    doc["schema_version"] = 1.into();
    doc["inputs"]["../outside"] = "bad".into();
    fs::write(&path, json(&doc)).unwrap();
    assert!(verify(&dir).unwrap_err().message.contains("Unsafe"));
    fs::write(&path, "{").unwrap();
    assert!(verify(&dir).is_err());
}
#[test]
fn path_policy() {
    for name in [
        "../note.txt",
        "/note.txt",
        "a/../note.txt",
        "C:\\note.txt",
        "../.env",
        ".git/key.txt",
        "target/x.txt",
        "dist/index.txt",
        "productions/a/test.txt",
        "notes/.env",
        "secrets.txt",
        "key.pem",
        "a//a.txt",
    ] {
        let src = STORY
            .replace("scenes/briefing.fountain", name)
            .replace("C:\\note", "C:/note");
        let files = [("Series.toml".into(), src), (name.into(), "".into())].into();
        assert!(InputSnapshot::from_files(files, false).is_err(), "{name}");
    }
    let opt = Options {
        metadata: Metadata {
            name: Some("../out".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(Record::capture(inputs(STORY, BODY), opt).is_err());
}
#[cfg(unix)]
#[test]
fn no_symlinks() {
    use std::os::unix::fs::symlink;
    let t = Temp::new("links");
    project(&t.path("src"), false);
    fs::rename(t.path("src/scenes"), t.path("external")).unwrap();
    symlink(t.path("external"), t.path("src/scenes")).unwrap();
    assert!(InputSnapshot::load(&t.path("src"), false).is_err());
    let r = record(STORY);
    assert!(r.write_to(&t.path("src/scenes/new")).is_err());
    assert!(!t.path("external/new").exists());
    r.write_to(&t.path("saved")).unwrap();
    fs::remove_file(t.path("saved/inputs/scenes/briefing.fountain")).unwrap();
    symlink(
        t.path("external/briefing.fountain"),
        t.path("saved/inputs/scenes/briefing.fountain"),
    )
    .unwrap();
    assert!(verify(&t.path("saved")).is_err())
}
#[test]
fn semantic_alignment() {
    let a = record(STORY);
    let d = compare(
        &a,
        &record(&STORY.replace("value=\"suspect\"", "value=\"yes\"")),
    );
    let first = d.first_divergence.unwrap();
    assert_eq!(first.scene.unwrap().0, "meeting");
    assert_eq!(first.character.unwrap().0, "morgan");
    assert_eq!(first.event.unwrap().0, "response");
    assert!(
        d.changes
            .iter()
            .any(|c| c.key == "people/morgan/beliefs/bridge-closed" && c.category == "final")
    );
    let b=record(&STORY.replacen("events = [","events = [\n{id=\"extra\",action={kind=\"claim\",who=\"ines\",fact=\"bridge-closed\",stance=\"guess\"}},",1));
    for (d, kind) in [(compare(&a, &b), "added"), (compare(&b, &a), "removed")] {
        let events: Vec<_> = d.changes.iter().filter(|v| v.category == "event").collect();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].change, kind);
        assert_eq!(events[0].key, "extra");
        assert_eq!(d.first_divergence.unwrap().event.unwrap().0, "extra");
        assert!(!d.changes.iter().any(|v| v.category == "event_order"))
    }
    let text = Record::capture(inputs(STORY, "Changed"), Options::default()).unwrap();
    assert!(
        compare(&a, &text)
            .changes
            .iter()
            .any(|v| v.category == "dialogue" && v.key == "meeting")
    );
    let label = Record::capture(
        inputs(STORY, BODY),
        Options {
            metadata: Metadata {
                scenario: Some("A".into()),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .unwrap();
    let d = compare(&a, &label);
    assert!(d.first_divergence.is_none());
    assert_eq!(d.narrative_match, Some(true));
    assert!(d.changes.iter().all(|c| c.category == "metadata"));
    let seeded = record(&format!("seed=12\n{STORY}"));
    let d = compare(&a, &seeded);
    assert_eq!(d.narrative_match, Some(true));
    assert!(d.changes.iter().any(|c| c.category == "execution"));
}
#[test]
fn compare_state_and_warnings() {
    let a = record(FLASHBACK);
    let b = record(
        &FLASHBACK
            .replace("ready = false", "ready = true")
            .replace("deferred = [\"task\"]", "deferred = []")
            .replacen("kind=\"learn\"", "kind=\"believe\",value=\"no\"", 1)
            .replace(
                "kind=\"reveal\",fact=\"flag\"",
                "kind=\"reveal\",fact=\"ready\"",
            )
            .replace("requires = [{kind=\"audience\",fact=\"flag\"}]", "")
            .replace("outcomes = [{kind=\"knows\",who=\"x\",fact=\"flag\"}]", ""),
    );
    assert!(b.manifest().success, "{:?}", b.diagnostics());
    let d = compare(&a, &b);
    assert_eq!(d.first_divergence.unwrap().phase, "initial");
    for key in [
        "facts/ready",
        "people/x/knowledge/flag",
        "people/x/beliefs/flag",
        "audience",
    ] {
        assert!(
            d.changes
                .iter()
                .any(|v| v.category == "final" && v.key == key),
            "{key}"
        )
    }
    assert!(
        d.changes
            .iter()
            .any(|c| c.category == "diagnostic" && c.change == "added")
    );
}
#[test]
fn cli_workflow() {
    let t = Temp::new("cli");
    project(&t.path("src"), false);
    let a = t.data(&["-C", "src", "produce", "-o", "a"], 0);
    assert_eq!(t.data(&["inspect", "a"], 0)["id"], a["id"]);
    assert_eq!(t.data(&["verify", "a"], 0)["verified"], true);
    assert!(
        t.data(
            &["trace", "a", "--scene", "meeting", "--character", "morgan"],
            0
        )
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["step"]["event"]["id"] == "response")
    );
    assert_eq!(
        t.data(
            &["state", "a", "--scene", "meeting", "--before", "--audience"],
            0
        )[0],
        "bridge-closed"
    );
    assert_eq!(
        t.data(&["state", "a", "--event", "14", "--character", "morgan"], 0)["beliefs"]["bridge-closed"],
        "suspect"
    );
    t.cli(&["-C", "src", "produce", "-o", "a"], 1);
    fs::write(
        t.path("src/Series.toml"),
        STORY.replace("value=\"suspect\"", "value=\"yes\""),
    )
    .unwrap();
    t.cli(&["-C", "src", "produce", "-o", "b"], 0);
    assert_eq!(
        t.data(&["diff", "a", "b", "--exit-code"], 3)["first_divergence"]["event"],
        "response"
    );
    assert!(t.cli(&["diff", "a", "b", "--stat"], 0).contains("response"));
    fs::write(t.path("src/Series.toml"), FAIL).unwrap();
    assert_eq!(
        t.data(&["-C", "src", "produce", "-o", "bad"], 1)["success"],
        false
    );
    t.cli(&["verify", "bad"], 0);
    fs::remove_dir_all(t.path("src")).unwrap();
    let report = t.data(&["reproduce", "a", "--output", "copy"], 0);
    assert_eq!(report["artifacts_match"], true);
    assert_eq!(report["narrative_match"], true);
    assert_eq!(
        t.data(&["diff", "a", "copy", "--exit-code"], 0)["changes"],
        serde_json::json!([])
    );
    t.cli(&["reproduce", "a", "--output", "a"], 1);
}

#[test]
fn independent_snapshot_and_exact_approvals() {
    let t = Temp::new("locked");
    let root = t.path("src");
    fs::create_dir_all(root.join("approved")).unwrap();
    let data = include_str!("slots.toml").replace(
        "choices = [\"D\",\"E\"]\npin = 1",
        "approved = \"approved/fixed.txt\"",
    );
    fs::write(root.join("Series.toml"), data).unwrap();
    fs::write(root.join("approved/fixed.txt"), "D\r\nE").unwrap();
    t.cli(&["-C", "src", "lock"], 0);
    t.cli(&["-C", "src", "produce", "--locked", "-o", "locked"], 0);
    let archived = Record::open(&t.path("locked")).unwrap();
    assert_eq!(archived.inputs().files().len(), 3);
    assert_eq!(archived.inputs().files()["approved/fixed.txt"], "D\r\nE");
    assert_eq!(
        archived.reproduce().unwrap().artifacts(),
        archived.artifacts()
    );
    fs::write(root.join("approved/fixed.txt"), "D\nE").unwrap();
    let invalid = Record::from_project(&root, true, Options::default()).unwrap();
    assert_eq!(invalid.diagnostics()[0]["code"], "E0500");
    assert!(invalid.artifacts().is_empty());
    fs::remove_file(t.path("locked/artifacts/production.json")).unwrap();
    assert_eq!(
        t.data(&["verify", "locked", "--inputs-only"], 0)["scope"],
        "inputs"
    );
    t.cli(&["verify", "locked"], 1);
    fs::remove_file(t.path("locked/inputs/Series.lock")).unwrap();
    t.cli(&["verify", "locked", "--inputs-only"], 1);
}
#[test]
fn orders_and_deletions() {
    let src = include_str!("../src/starter.toml");
    let extra = "\n[[scenes]]\nid='next'\nepisode='short'\nat=2\nlocation='stage'\ncast=[]\n";
    let a = record(src);
    let b = record(&format!("{src}{extra}"));
    let d = compare(&a, &b);
    assert!(
        d.changes
            .iter()
            .any(|c| c.category == "scene" && c.change == "added")
    );
    assert!(!d.changes.iter().any(|c| c.category == "order"));
    assert!(
        compare(&b, &a)
            .changes
            .iter()
            .any(|c| c.category == "scene" && c.change == "removed")
    );
    let (head, body) = src.split_once("[[scenes]]").unwrap();
    let swapped = record(&format!("{head}{extra}\n[[scenes]]{body}"));
    let d = compare(&b, &swapped);
    assert_eq!(d.first_divergence.unwrap().phase, "presentation");
    assert!(
        d.changes
            .iter()
            .any(|c| c.category == "order" && c.key == "presentation")
    );
    let later = record(&format!("{src}{}", extra.replace("at=2", "at=0")));
    assert!(
        compare(&b, &later)
            .changes
            .iter()
            .any(|c| c.category == "order" && c.key == "story")
    );
    let events=STORY.replace("{id=\"transmission\"","{id=\"pad\",action={kind=\"claim\",who=\"ines\",fact=\"bridge-closed\",stance=\"guess\"}},\n  {id=\"transmission\"");
    let mut lines: Vec<_> = events.lines().collect();
    let i = lines.iter().position(|l| l.contains("id=\"pad\"")).unwrap();
    lines.swap(i, i + 1);
    let d = compare(&record(&events), &record(&lines.join("\n")));
    assert!(
        d.changes
            .iter()
            .any(|c| c.category == "event_order" && c.key == "radio")
    );
}
#[test]
fn strict_and_diagnostic_changes() {
    let src = FLASHBACK.replace("deferred = [\"task\"]", "deferred = []");
    let strict = Record::capture(
        inputs(&src, BODY),
        Options {
            strict: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (strict.manifest().warnings, strict.manifest().errors),
        (1, 1)
    );
    strict.verify().unwrap();
    let a = record(&src);
    let b = record(&src.replace("task", "obligation"));
    assert!(
        compare(&a, &b)
            .changes
            .iter()
            .any(|d| d.category == "diagnostic" && d.change == "changed")
    );
    assert!(
        compare(&a, &record(FLASHBACK))
            .changes
            .iter()
            .any(|d| d.category == "diagnostic" && d.change == "removed")
    );
}
#[test]
fn file_times_and_comments_do_not_affect_semantics() {
    let t = Temp::new("mtime");
    project(&t.0, false);
    let a = Record::from_project(&t.0, false, Options::default()).unwrap();
    let path = t.path("Series.toml");
    let f = fs::File::options().write(true).open(path).unwrap();
    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(123456789))
        .unwrap();
    let b = Record::from_project(&t.0, false, Options::default()).unwrap();
    assert_eq!(a.manifest().id, b.manifest().id);
    let commented = record(&format!("# note\n{STORY}"));
    let d = compare(&a, &commented);
    assert!(!d.inputs_match);
    assert!(!d.trace_match);
    assert_eq!(d.narrative_match, Some(true));
    assert!(d.first_divergence.is_none());
}
#[test]
fn forgetting_initial_knowledge_round_trips_null() {
    let t = Temp::new("forget");
    let p=STORY.replace("id=\"broadcast\",action={kind=\"reveal\"","id=\"forget\",action={kind=\"forget\",who=\"ines\",fact=\"bridge-closed\"}},\n {id=\"broadcast\",action={kind=\"reveal\"");
    let r = record(&p);
    assert!(r.manifest().success);
    r.write_to(&t.path("saved")).unwrap();
    let loaded = Record::open(&t.path("saved")).unwrap();
    assert!(
        loaded.state(Boundary::Final).unwrap().people[&CharacterId("ines".into())]
            .knowledge
            .is_empty()
    );
}
