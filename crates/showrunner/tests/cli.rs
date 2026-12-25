use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
fn cli(root: &Path, args: &[&str], exit: i32) -> Output {
    let o = Command::new(env!("CARGO_BIN_EXE_showrunner"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(exit), "{args:?} {o:?}");
    o
}
struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("showrunner-{}-{name}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
#[test]
fn diagnostics() {
    let tmp = Temp::new("errors");
    fs::write(tmp.0.join("Series.toml"), include_str!("order.toml")).unwrap();
    let d: serde_json::Value =
        serde_json::from_slice(&cli(&tmp.0, &["check", "--json"], 1).stdout).unwrap();
    assert_eq!(d["code"], "E0200");
    assert_eq!(d["event"], "check");
    cli(&tmp.0, &["missing-command"], 2);
}
fn slots(root: &Path) {
    let data = include_str!("slots.toml").replace(
        "choices = [\"D\",\"E\"]\npin = 1",
        "approved = \"approved/last.txt\"",
    );
    fs::write(root.join("Series.toml"), data).unwrap();
}
#[test]
fn paths_and_failed_builds() {
    let tmp = Temp::new("paths");
    for dir in ["a", "b"] {
        cli(&tmp.0, &["init", dir], 0);
        let root = tmp.0.join(dir);
        cli(&root, &["build"], 0);
        cli(&root, &["build"], 0);
        assert!(root.join("dist/production.json").is_file());
        let before = fs::read(root.join("dist/manifest.json")).unwrap();
        fs::write(root.join("Series.toml"), "invalid").unwrap();
        cli(&root, &["build"], 1);
        assert_eq!(before, fs::read(root.join("dist/manifest.json")).unwrap());
    }
    for entry in fs::read_dir(tmp.0.join("a/dist")).unwrap() {
        let e = entry.unwrap();
        assert_eq!(
            fs::read(e.path()).unwrap(),
            fs::read(tmp.0.join("b/dist").join(e.file_name())).unwrap()
        )
    }
}
#[test]
fn locked_offline() {
    let tmp = Temp::new("locks");
    let root = &tmp.0;
    fs::create_dir(root.join("approved")).unwrap();
    slots(root);
    fs::write(root.join("approved/last.txt"), "1").unwrap();
    cli(root, &["lock"], 0);
    let args = ["build", "--offline", "--locked"];
    cli(root, &args, 0);
    let draft = root.join("dist/short.fountain");
    let old = fs::read(&draft).unwrap();
    fs::write(root.join("approved/last.txt"), "Edited").unwrap();
    cli(root, &args, 1);
    assert_eq!(old, fs::read(&draft).unwrap());
    cli(root, &["lock"], 0);
    cli(root, &args, 0);
    assert!(fs::read_to_string(draft).unwrap().contains("Edited"));
}
#[test]
fn warnings_are_optional() {
    let tmp = Temp::new("lint");
    let src = include_str!("../src/starter.toml");
    let path = tmp.0.join("Series.toml");
    fs::write(&path, format!("target_seconds=1\n{src}\nseconds=2")).unwrap();
    cli(&tmp.0, &["check"], 0);
    cli(&tmp.0, &["check", "--strict"], 1);
    fs::write(
        path,
        format!("allow=['W0404']\ntarget_seconds=1\n{src}\nseconds=2"),
    )
    .unwrap();
    cli(&tmp.0, &["check", "--strict"], 0);
}

#[test]
fn approved_bytes_are_exact() {
    let tmp = Temp::new("approved");
    let root = &tmp.0;
    fs::create_dir(root.join("approved")).unwrap();
    slots(root);
    let approved = root.join("approved/last.txt");
    fs::write(&approved, b"First.\r\nSecond.").unwrap();
    cli(root, &["lock"], 0);
    cli(root, &["build", "--locked"], 0);
    assert!(
        fs::read_to_string(root.join("dist/short.fountain"))
            .unwrap()
            .contains("First.\r\nSecond.")
    );
    fs::write(approved, b"First.\nSecond.").unwrap();
    cli(root, &["build", "--locked"], 1);
}
