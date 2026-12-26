//! Engine provenance is fixed at build time, never inferred from a writer's cwd.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
fn fingerprint(dir: &Path, files: &mut Vec<PathBuf>) {
    for item in fs::read_dir(dir).unwrap() {
        let item = item.unwrap();
        if item.file_type().unwrap().is_dir() {
            fingerprint(&item.path(), files)
        } else if item.file_type().unwrap().is_file() {
            files.push(item.path())
        }
    }
}
fn main() {
    for key in ["SHOWRUNNER_REVISION", "SHOWRUNNER_DIRTY"] {
        println!("cargo:rerun-if-env-changed={key}")
    }
    let mut files = vec![PathBuf::from("build.rs"), PathBuf::from("Cargo.toml")];
    fingerprint(Path::new("src"), &mut files);
    println!("cargo:rerun-if-changed=src");
    let root = Path::new("../..");
    let workspace = root.join("crates/showrunner").canonicalize().ok() == env::current_dir().ok();
    if workspace {
        fingerprint(&root.join("skills/showrunner/references"), &mut files);
        for file in ["Cargo.toml", "Cargo.lock"] {
            if root.join(file).is_file() {
                files.push(root.join(file))
            }
        }
    }
    files.sort();
    let mut hash = blake3::Hasher::new();
    for path in files {
        println!("cargo:rerun-if-changed={}", path.display());
        let name = path.to_str().unwrap().replace('\\', "/");
        let bytes = fs::read(&path).unwrap();
        hash.update(&(name.len() as u64).to_le_bytes())
            .update(name.as_bytes())
            .update(blake3::hash(&bytes).as_bytes());
    }
    println!("cargo:rustc-env=SR_SOURCE={}", hash.finalize().to_hex());
    let mut revision = env::var("SHOWRUNNER_REVISION")
        .ok()
        .filter(|s| !s.is_empty());
    let mut dirty = env::var("SHOWRUNNER_DIRTY").ok().filter(|s| !s.is_empty());
    if revision.is_none()
        && workspace
        && root.join(".git").exists()
        && git(
            root,
            &[
                "ls-files",
                "--error-unmatch",
                "crates/showrunner/src/lib.rs",
            ],
        )
        .is_some()
    {
        if let Some(gitdir) = git(root, &["rev-parse", "--absolute-git-dir"]) {
            for file in ["HEAD", "index", "packed-refs"] {
                let path = Path::new(&gitdir).join(file);
                if path.exists() {
                    println!("cargo:rerun-if-changed={}", path.display())
                }
            }
            if let Some(r) = git(root, &["symbolic-ref", "-q", "HEAD"]) {
                println!("cargo:rerun-if-changed={gitdir}/{r}")
            }
        }
        revision = git(root, &["rev-parse", "--verify", "HEAD"]);
        dirty = git(root, &["status", "--porcelain", "--untracked-files=normal"])
            .map(|s| (!s.is_empty()).to_string());
    }
    if let Some(r) = revision {
        assert!(
            matches!(r.len(), 40 | 64) && r.bytes().all(|b| b.is_ascii_hexdigit()),
            "SHOWRUNNER_REVISION must be a full Git object ID"
        );
        println!("cargo:rustc-env=SR_REVISION={r}");
        if let Some(d) = dirty {
            assert!(
                matches!(d.as_str(), "true" | "false"),
                "SHOWRUNNER_DIRTY must be true or false"
            );
            println!("cargo:rustc-env=SR_DIRTY={d}")
        }
    }
}
