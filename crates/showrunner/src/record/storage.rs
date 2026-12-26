//! Explicit filesystem boundary. No archive-supplied path is used to walk disk.
use super::*;
use std::path::{Component, PathBuf};
fn safe(path: &str) -> ResultOf<()> {
    if path.len() > 1024
        || path.split('/').count() > 32
        || path.split('/').any(|part| {
            let lower = part.to_ascii_lowercase();
            let stem = lower.split('.').next().unwrap();
            part.is_empty()
                || part.starts_with('.')
                || part.ends_with(['.', ' ', '~'])
                || part.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
                || part.chars().any(char::is_control)
                || matches!(
                    lower.as_str(),
                    "target" | "dist" | "productions" | "candidates" | "node_modules"
                )
                || matches!(
                    stem,
                    "con"
                        | "prn"
                        | "aux"
                        | "nul"
                        | "credentials"
                        | "secrets"
                        | "secret"
                        | "id_rsa"
                        | "id_ed25519"
                )
                || (stem.len() == 4
                    && (stem.starts_with("com") || stem.starts_with("lpt"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
    {
        return Err(invalid(format!(
            "Unsafe or reserved relative path {path:?}"
        )));
    }
    Ok(())
}
fn source_path(name: &str) -> ResultOf<()> {
    safe(name)?;
    if !matches!(name, "Series.toml" | "Series.lock")
        && !matches!(name.rsplit('.').next(), Some("fountain" | "txt" | "md"))
    {
        return Err(invalid(format!(
            "Unsupported source path {name:?}. Use .fountain, .txt or .md"
        )));
    }
    Ok(())
}
fn validate_names<'a>(paths: impl Iterator<Item = &'a String>) -> ResultOf<()> {
    let mut seen = BTreeMap::new();
    for name in paths {
        safe(name)?;
        let mut prefix = String::new();
        for segment in name.split('/') {
            prefix.push('/');
            prefix.push_str(segment);
            let leaf = name.len() + 1 == prefix.len();
            if let Some((original, file)) =
                seen.insert(prefix.to_lowercase(), (prefix.clone(), leaf))
                && (file || leaf || original != prefix)
            {
                return Err(invalid(format!("Colliding archive path {name}")));
            }
        }
    }
    Ok(())
}
fn io(e: std::io::Error) -> Box<Diagnostic> {
    invalid(e)
}
fn read_file(path: &Path, name: &str) -> ResultOf<String> {
    let meta = fs::symlink_metadata(path).map_err(|e| invalid(format!("{name}: {e}")))?;
    if !meta.is_file() {
        return Err(invalid(format!("Expected regular file {name}")));
    }
    fs::read_to_string(path).map_err(|e| invalid(format!("{name}: {e}")))
}
/// Exact inputs, read once per distinct path. Unreferenced files are dropped.
#[derive(Clone, Debug)]
pub struct InputSnapshot {
    pub(super) files: Files,
}
impl InputSnapshot {
    fn collect(mut get: impl FnMut(&str) -> ResultOf<String>, locked: bool) -> ResultOf<Self> {
        let mut files = Files::new();
        let mut fetch = |name: &str| -> ResultOf<String> {
            source_path(name)?;
            if let Some(text) = files.get(name) {
                return Ok(text.clone());
            }
            let data = get(name)?;
            files.insert(name.into(), data.clone());
            Ok(data)
        };
        // Use the compiler's actual reads. A parse/semantic error is captured
        // later, but an unsafe or missing file makes snapshotting impossible.
        let mut failed_read = None;
        let mut seen_series = false;
        let _ = resolve_inputs(|name| {
            if name == "Series.lock" || name == "Series.toml" && seen_series {
                failed_read = Some(invalid("Reserved input name"));
                return Err(invalid("Reserved input name"));
            }
            seen_series = true;
            fetch(name).inspect_err(|d| failed_read = Some(d.clone()))
        });
        if let Some(d) = failed_read {
            return Err(d);
        }
        if locked {
            fetch("Series.lock")?;
        }
        validate_names(files.keys())?;
        Ok(Self { files })
    }
    /// Snapshot an explicit set of in-memory files using the compiler dependency graph.
    pub fn from_files(files: Files, locked: bool) -> ResultOf<Self> {
        Self::collect(
            |name| {
                files
                    .get(name)
                    .cloned()
                    .ok_or_else(|| invalid(format!("Missing input {name}")))
            },
            locked,
        )
    }
    /// Read only the declared UTF-8 project dependencies. Reject all links below root.
    pub fn load(root: &Path, locked: bool) -> ResultOf<Self> {
        let root = fs::canonicalize(root).map_err(io)?;
        Self::collect(
            |name| {
                let mut path = root.clone();
                for part in name.split('/') {
                    path.push(part);
                    if path.is_symlink() {
                        return Err(invalid(format!("Symlink in source path {name}")));
                    }
                    if path.is_dir() && path.join("manifest.json").symlink_metadata().is_ok() {
                        return Err(invalid("Nested build or record in input path"));
                    }
                }
                read_file(&path, name)
            },
            locked,
        )
    }
    /// Open and check the manifest and input subtree only. No artifacts are needed.
    pub fn from_archive(root: &Path) -> ResultOf<Self> {
        let m = read_manifest(root)?;
        let dir = root.join("inputs");
        directory(&dir, false)?;
        let mut files = Files::new();
        walk(&dir, "", &mut files)?;
        let inputs = Self { files };
        inputs.verify(&m)?;
        Ok(inputs)
    }
    /// UTF-8 files keyed by source-relative path.
    pub fn files(&self) -> &Files {
        &self.files
    }
    /// Hash of the ordered file digest map.
    pub fn digest(&self) -> String {
        hash(&json(&hashes(&self.files)))
    }
    /// Compare exact bytes and membership against a manifest.
    pub fn verify(&self, manifest: &Manifest) -> ResultOf<()> {
        if hashes(&self.files) != manifest.inputs || self.digest() != manifest.input_digest {
            return Err(invalid("Input digest mismatch"));
        }
        Ok(())
    }
    pub(super) fn read(&self, path: &str) -> ResultOf<String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| invalid(format!("Missing input {path}")))
    }
}
fn directory(root: &Path, create: bool) -> ResultOf<()> {
    let root = if root.as_os_str().is_empty() {
        std::path::Path::new(".")
    } else {
        root
    };
    let absolute = std::path::absolute(root).map_err(io)?;
    let root = absolute.as_path();
    let mut current = PathBuf::new();
    for component in root.components() {
        match component {
            Component::ParentDir => {
                return Err(invalid("Use an absolute path instead of parent traversal"));
            }
            Component::CurDir => continue,
            _ => current.push(component),
        }
        if create && !current.try_exists().map_err(io)? {
            fs::create_dir(&current).map_err(io)?;
        }
        if !fs::symlink_metadata(&current).map_err(io)?.is_dir() {
            return Err(invalid(format!(
                "Expected a real directory at {}",
                current.display()
            )));
        }
        if create && current.join("manifest.json").symlink_metadata().is_ok() {
            return Err(invalid(
                "Cannot create a production inside an existing record",
            ));
        }
    }
    Ok(())
}
fn walk(root: &Path, prefix: &str, files: &mut Files) -> ResultOf<()> {
    let mut entries = fs::read_dir(root)
        .map_err(io)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io)?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid("Non-UTF-8 file name"))?;
        let key = format!("{prefix}{name}");
        safe(&key)?;
        let ty = entry.file_type().map_err(io)?;
        if ty.is_dir() {
            walk(&entry.path(), &format!("{key}/"), files)?
        } else if ty.is_file() {
            files.insert(key.clone(), read_file(&entry.path(), &key)?);
        } else {
            return Err(invalid(format!(
                "Links and special files forbidden at {key}"
            )));
        }
    }
    Ok(())
}
fn decode<T: serde::de::DeserializeOwned>(text: &str) -> ResultOf<T> {
    serde_json::from_str(text).map_err(invalid)
}
fn take(files: &mut Files, path: &str, digest: &str) -> ResultOf<String> {
    let text = files
        .remove(path)
        .ok_or_else(|| invalid(format!("Missing file {path}")))?;
    if hash(&text) != digest {
        return Err(invalid(format!("Digest mismatch for {path}")));
    }
    Ok(text)
}
fn group(files: &mut Files, prefix: &str, index: &Files) -> ResultOf<Files> {
    index
        .iter()
        .map(|(key, digest)| {
            Ok((
                key.clone(),
                take(files, &format!("{prefix}/{key}"), digest)?,
            ))
        })
        .collect()
}
fn read_manifest(root: &Path) -> ResultOf<Manifest> {
    directory(root, false)?;
    let raw = read_file(&root.join("manifest.json"), "manifest.json")?;
    let header: Value = decode(&raw)?;
    if header["schema_version"] != 1 {
        return Err(error(
            "E0701",
            format!("Unsupported production schema {}", header["schema_version"]),
        ));
    }
    let m: Manifest = decode(&raw)?;
    m.validate_labels()?;
    for name in m.inputs.keys() {
        source_path(name)?
    }
    validate_names(m.inputs.keys())?;
    validate_names(m.artifacts.keys())?;
    if raw != json(&m)
        || m.identity() != m.id
        || hash(&json(&m.engine)) != m.engine_digest
        || hash(&json(&m.execution)) != m.execution_digest
    {
        return Err(invalid(
            "Invalid manifest encoding, identity or provenance digest",
        ));
    }
    if !m.inputs.contains_key("Series.toml")
        || m.execution.locked != m.inputs.contains_key("Series.lock")
    {
        return Err(invalid("Invalid input inventory"));
    }
    if hash(&json(&m.inputs)) != m.input_digest {
        return Err(invalid("Inconsistent input digest"));
    }
    Ok(m)
}
impl Record {
    fn payloads(&self) -> Files {
        let mut files = Files::new();
        for (prefix, group) in [
            ("inputs", &self.inputs.files),
            ("artifacts", &self.artifacts),
        ] {
            for (path, data) in group {
                files.insert(format!("{prefix}/{path}"), data.clone());
            }
        }
        files.insert("trace/events.jsonl".into(), lines(&self.trace));
        if let Some(state) = &self.initial {
            files.insert("trace/initial.json".into(), json(state));
        }
        files.insert("diagnostics.json".into(), json(&self.diagnostics));
        files
    }
    /// Exclusively reserve a new directory. The manifest rename is the commit point.
    pub fn write_to(&self, root: &Path) -> ResultOf<()> {
        let name = root
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| invalid("Give the archive a directory name"))?;
        safe(name)?;
        if root.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(invalid("Parent traversal in output path"));
        }
        let files = self.payloads();
        validate_names(files.keys())?;
        directory(
            root.parent().ok_or_else(|| invalid("Invalid output"))?,
            true,
        )?;
        fs::create_dir(root).map_err(|e| {
            invalid(format!(
                "Cannot reserve {} for capture ({e}). Choose a new directory.",
                root.display()
            ))
        })?;
        for (key, text) in files {
            let path = root.join(key);
            fs::create_dir_all(path.parent().unwrap()).map_err(io)?;
            fs::write(path, text).map_err(io)?;
        }
        let pending = root.join(".incomplete");
        fs::write(&pending, json(&self.manifest)).map_err(io)?;
        fs::rename(pending, root.join("manifest.json")).map_err(io)
    }
    /// Verify the complete file inventory and load without compiling or executing any input.
    pub fn open(root: &Path) -> ResultOf<Self> {
        let m = read_manifest(root)?;
        let mut files = Files::new();
        walk(root, "", &mut files)?;
        if files.remove("manifest.json") != Some(json(&m)) {
            return Err(invalid("Manifest changed while reading"));
        }
        let inputs = InputSnapshot {
            files: group(&mut files, "inputs", &m.inputs)?,
        };
        inputs.verify(&m)?;
        let artifacts = group(&mut files, "artifacts", &m.artifacts)?;
        let log = take(&mut files, "trace/events.jsonl", &m.trace_digest)?;
        let trace = log
            .lines()
            .map(decode::<TraceEvent>)
            .collect::<ResultOf<Vec<_>>>()?;
        let initial = if let Some(d) = &m.initial_digest {
            Some(decode::<State>(&take(
                &mut files,
                "trace/initial.json",
                d,
            )?)?)
        } else {
            None
        };
        let diagnostics = decode::<Vec<Value>>(&take(
            &mut files,
            "diagnostics.json",
            &m.diagnostics_digest,
        )?)?;
        if let Some(key) = files.keys().next() {
            return Err(invalid(format!("Unexpected file {key}")));
        }
        let record = Self {
            manifest: m,
            trace,
            initial,
            diagnostics,
            artifacts,
            inputs,
        };
        record.verify()?;
        Ok(record)
    }
    /// Check canonical payloads, trace sequence, terminal state and manifest invariants.
    pub fn verify(&self) -> ResultOf<()> {
        let m = &self.manifest;
        self.inputs.verify(m)?;
        if m.schema_version != 1
            || m.id != m.identity()
            || hashes(&self.artifacts) != m.artifacts
            || hash(&lines(&self.trace)) != m.trace_digest
            || hash(&json(&self.diagnostics)) != m.diagnostics_digest
            || self.initial.as_ref().map(|s| hash(&json(s))) != m.initial_digest
            || narrative_digest(&self.artifacts, &self.trace)? != m.narrative_digest
        {
            return Err(invalid("Canonical production digest mismatch"));
        }
        let events = &self.trace;
        let count = |level: &str| {
            self.diagnostics
                .iter()
                .filter(|v| v["severity"] == level)
                .count()
        };
        if count("error") != m.errors
            || self.diagnostics.len() != count("error") + count("warning")
            || events
                .iter()
                .filter(|t| matches!(t.step, Step::Initialized))
                .count()
                != usize::from(self.initial.is_some())
            || events.iter().any(|t| {
                !t.changes.is_empty()
                    && !matches!(
                        t.step,
                        Step::Event { applied: true, .. } | Step::Reveal { .. }
                    )
            })
            || count("warning") != m.warnings
            || m.success != (m.errors == 0)
            || !matches!(events.first().map(|e| &e.step), Some(Step::Started))
            || !matches!(
                (m.success, events.last().map(|e| &e.step)),
                (true, Some(Step::Succeeded)) | (false, Some(Step::Failed))
            )
            || events.iter().enumerate().any(|(i, t)| t.sequence != i + 1)
            || events
                .iter()
                .filter_map(|t| {
                    if let Step::Diagnostic { index } = t.step {
                        Some(index)
                    } else {
                        None
                    }
                })
                .ne(0..self.diagnostics.len())
        {
            return Err(invalid("Inconsistent status, trace or diagnostics"));
        }
        if m.success {
            let doc = narrative(&self.artifacts)?
                .ok_or_else(|| invalid("Missing compiled production"))?;
            if json!(self.state(Boundary::Final)?) != doc["state"] {
                return Err(invalid("Trace does not reconstruct compiled state"));
            }
            let nested: Value = decode(
                self.artifacts
                    .get("manifest.json")
                    .ok_or_else(|| invalid("Missing renderer manifest"))?,
            )?;
            let mut expected = m.artifacts.clone();
            expected.remove("manifest.json");
            if nested["blake3"] != json!(expected) {
                return Err(invalid("Inconsistent renderer manifest"));
            }
        } else if !self.artifacts.is_empty() {
            return Err(invalid("Unexpected artifacts for failed attempt"));
        } else if self.initial.is_some() {
            self.state(Boundary::Sequence(events.len()))?;
        }
        Ok(())
    }
}
/// Verify a directory without compilation. Returns the validated manifest.
pub fn verify(path: &Path) -> ResultOf<Manifest> {
    Ok(Record::open(path)?.manifest)
}

/// Read a window with bounded memory. Check manifest and exact trace digest.
/// Use verify separately for the archive's other payloads and state reconstruction.
pub fn trace_window(
    root: &Path,
    offset: usize,
    limit: usize,
) -> ResultOf<(Vec<TraceEvent>, Option<usize>)> {
    use std::io::{BufRead, BufReader};
    if !(1..=100).contains(&limit) {
        return Err(invalid("Trace limit is 1–100"));
    }
    let manifest = read_manifest(root)?;
    let dir = root.join("trace");
    directory(&dir, false)?;
    let path = dir.join("events.jsonl");
    if !fs::symlink_metadata(&path).map_err(io)?.is_file() {
        return Err(invalid("Expected regular events.jsonl"));
    }
    let mut input = BufReader::new(fs::File::open(path).map_err(io)?);
    let mut hash = blake3::Hasher::new();
    let mut line = String::new();
    let mut index = 0;
    let mut page = Vec::new();
    let end = offset.saturating_add(limit);
    loop {
        line.clear();
        if input.read_line(&mut line).map_err(io)? == 0 {
            break;
        }
        hash.update(line.as_bytes());
        if (offset..end).contains(&index) {
            let event: TraceEvent = decode(&line)?;
            if event.sequence != index + 1 {
                return Err(invalid("Invalid trace sequence"));
            }
            page.push(event)
        }
        index += 1;
    }
    if hash.finalize().to_hex().as_str() != manifest.trace_digest {
        return Err(invalid("Trace digest mismatch"));
    }
    Ok((page, (index > end).then_some(end)))
}
