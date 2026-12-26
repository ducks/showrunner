use super::*;
use std::io::Write;
use toml_edit::{DocumentMut, value};

fn guard(path: &Path) -> ResultOf<()> {
    if path.is_symlink() {
        return Err(problem("Links are not supported in a writers' room"));
    }
    Ok(())
}
fn editable(root: &Path) -> ResultOf<()> {
    if root
        .ancestors()
        .any(|parent| parent.join("manifest.json").symlink_metadata().is_ok())
    {
        return Err(problem(
            "Cannot edit a captured production or build directory",
        ));
    }
    Ok(())
}
fn replace(dir: &Path, name: &str, data: &str) -> ResultOf<()> {
    let tmp = dir.join(format!(".pending-{}", std::process::id()));
    let mut file = fs::File::create_new(&tmp).map_err(problem)?;
    let result = file
        .write_all(data.as_bytes())
        .and_then(|_| fs::rename(&tmp, dir.join(name)));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(problem)
}
impl Room {
    /// Add only the optional development folder to a new or existing project.
    pub fn init(root: &Path) -> ResultOf<Self> {
        if let Some(existing) = root.ancestors().find(|p| p.exists()) {
            editable(&existing.canonicalize().map_err(problem)?)?;
        }
        fs::create_dir_all(root).map_err(problem)?;
        editable(&root.canonicalize().map_err(problem)?)?;
        let dir = root.join("development");
        fs::create_dir(&dir).map_err(problem)?;
        replace(
            &dir,
            "spec.toml",
            "kind = \"series\"\nid = \"spec\"\nstatus = \"draft\"\nconstraints = []\n\n[details]\n# Series specification\npremise = \"\"\ntone = \"\"\n",
        )?;
        Self::load(root)
    }
    /// Read direct children only. Missing references are reported by validate.
    pub fn load(root: &Path) -> ResultOf<Self> {
        let root = fs::canonicalize(root).map_err(problem)?;
        if !root.is_dir() {
            return Err(problem("Expected project directory"));
        }
        let dir = root.join("development");
        guard(&dir)?;
        let mut files = BTreeMap::new();
        let mut docs = BTreeMap::new();
        if dir.try_exists().map_err(problem)? {
            let mut paths = fs::read_dir(dir)
                .map_err(problem)?
                .map(|e| e.map(|f| f.path()))
                .collect::<std::io::Result<Vec<_>>>()
                .map_err(problem)?;
            paths.sort();
            let mut names = BTreeSet::new();
            for p in paths {
                guard(&p)?;
                if !matches!(
                    p.extension().and_then(|x| x.to_str()),
                    Some("toml" | "md" | "fountain")
                ) {
                    continue;
                }
                let stem = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| problem("Expected UTF-8 ID"))?;
                valid(stem)?;
                let name = p.file_name().unwrap().to_str().unwrap();
                if !names.insert(name.to_ascii_lowercase()) || !p.is_file() {
                    return Err(problem(format!("Ambiguous or invalid {name}")));
                }
                let text = fs::read_to_string(&p).map_err(problem)?;
                if name.ends_with(".toml") {
                    let e: Entity =
                        toml::from_str(&text).map_err(|e| problem(format!("{name} {e}")))?;
                    if e.id != stem {
                        return Err(problem(format!("ID must match {stem}")));
                    }
                    e.shape()?;
                    docs.insert(e.id.clone(), e);
                }
                files.insert(name.to_string(), text);
            }
        }
        let revision = blake3::hash(crate::json(&files).as_bytes())
            .to_hex()
            .to_string();
        Ok(Self {
            root,
            docs,
            files,
            revision,
        })
    }
    fn edit(&self, id: &str) -> ResultOf<DocumentMut> {
        self.get(id)?;
        self.files[&format!("{id}.toml")].parse().map_err(problem)
    }
    /// Serialize cooperating writers and check against fresh bytes, including editor changes.
    fn save(&self, expected: &str, updates: Vec<(String, String)>) -> ResultOf<Self> {
        let dir = self.root.join("development");
        guard(&dir)?;
        editable(&dir)?;
        let lock = dir.join(".room-lock");
        guard(&lock)?;
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)
            .map_err(problem)?;
        file.lock().map_err(problem)?;
        if expected != self.revision || Self::load(&self.root)?.revision != expected {
            return Err(problem(
                "Stale revision. Reload the room and review your edits.",
            ));
        }
        let mut next = self.clone();
        for (name, text) in &updates {
            if self
                .files
                .keys()
                .any(|old| old != name && old.eq_ignore_ascii_case(name))
            {
                return Err(problem("Case collision"));
            }
            if let Some(id) = name.strip_suffix(".toml") {
                let e: Entity = toml::from_str(text).map_err(problem)?;
                e.shape()?;
                if e.id != id {
                    return Err(problem("Identity cannot change"));
                }
                next.docs.insert(e.id.clone(), e);
            }
        }
        let old = self.validate();
        if let Some(issue) = next.validate().into_iter().find(|i| !old.contains(i)) {
            return Err(problem(issue));
        }
        for (index, (name, text)) in updates.iter().enumerate() {
            if let Err(err) = replace(&dir, name, text) {
                // Approval updates two existing documents. Restore the first on ordinary I/O failure.
                for (prior, _) in &updates[..index] {
                    if let Some(old) = self.files.get(prior) {
                        replace(&dir, prior, old)?;
                    }
                }
                return Err(err);
            }
        }
        Self::load(&self.root)
    }
    /// Create a document (no revision) or replace a reviewed document (revision required).
    pub fn put(&self, text: &str, expected: Option<&str>) -> ResultOf<Self> {
        let e: Entity = toml::from_str(text).map_err(problem)?;
        e.shape()?;
        let old = self.docs.get(&e.id);
        if old.is_some() != expected.is_some() {
            return Err(problem(
                "Existing IDs require a revision. Omit it for new IDs.",
            ));
        }
        if let Some(o) = old
            && (o.kind != e.kind
                || o.kind == Proposal
                    && matches!(
                        o.status,
                        Status::Accepted | Status::Rejected | Status::Superseded
                    ))
        {
            return Err(problem("Kind or closed proposal cannot change"));
        }
        if e.kind == Proposal && e.status == Status::Accepted {
            return Err(problem("Preview and explicitly apply a proposed change"));
        }
        self.save(
            expected.unwrap_or(&self.revision),
            vec![(format!("{}.toml", e.id), text.into())],
        )
    }
    pub fn draft(&self, id: &str, text: &str, expected: &str) -> ResultOf<Self> {
        if self.get(id)?.kind != Scene {
            return Err(problem("Expected scene"));
        }
        self.save(expected, vec![(format!("{id}.fountain"), text.into())])
    }
    pub fn reorder(&self, id: &str, order: i32, expected: &str) -> ResultOf<Self> {
        if self.get(id)?.kind != Beat {
            return Err(problem("Expected beat"));
        }
        let mut doc = self.edit(id)?;
        doc["order"] = value(order as i64);
        self.save(expected, vec![(format!("{id}.toml"), doc.to_string())])
    }
    fn proposal(&self, id: &str) -> ResultOf<(&Entity, &Change)> {
        let e = self.get(id)?;
        let c = e
            .change
            .as_ref()
            .ok_or_else(|| problem("Expected a proposal"))?;
        let target = self.get(e.target.as_deref().unwrap())?;
        if matches!(target.kind, Proposal | Note) {
            return Err(problem("Target a creative document"));
        }
        Ok((target, c))
    }
    pub fn preview(&self, id: &str) -> ResultOf<Value> {
        let (target, c) = self.proposal(id)?;
        Ok(
            json!({"proposal":id,"revision":self.revision,"target":target.id,"field":c.field,"before":target.details.get(&c.field),"after":c.value,"status":self.get(id)?.status}),
        )
    }
    /// Explicit approval affects creative details only. The compiler never reads them.
    pub fn apply(&self, id: &str, expected: &str) -> ResultOf<Self> {
        let (t, c) = self.proposal(id)?;
        if self.get(id)?.status != Status::Proposed {
            return Err(problem("Only proposed changes may be accepted"));
        }
        let mut target = self.edit(&t.id)?;
        if !target.contains_key("details") {
            target["details"] = toml_edit::Item::Table(toml_edit::Table::new());
        }
        target["details"][&c.field] = value(&c.value);
        let mut p = self.edit(id)?;
        p["status"] = value("accepted");
        self.save(
            expected,
            vec![
                (format!("{}.toml", t.id), target.to_string()),
                (format!("{id}.toml"), p.to_string()),
            ],
        )
    }
    pub(super) fn runs(&self) -> ResultOf<PathBuf> {
        let dir = self.root.join("productions");
        guard(&dir)?;
        Ok(dir)
    }
    pub fn productions(&self) -> ResultOf<Vec<String>> {
        let dir = self.runs()?;
        let mut ids = vec![];
        if dir.exists() {
            for e in fs::read_dir(dir).map_err(problem)? {
                let e = e.map_err(problem)?;
                guard(&e.path())?;
                let id = e.file_name().to_string_lossy().to_string();
                if valid(&id).is_ok() && e.path().join("manifest.json").is_file() {
                    ids.push(id)
                }
            }
        }
        ids.sort();
        Ok(ids)
    }
    pub fn open(&self, id: &str) -> ResultOf<Record> {
        valid(id)?;
        let path = self.runs()?.join(id);
        guard(&path)?;
        Record::open(&path)
    }
    pub fn persist(&self, id: &str, record: &Record) -> ResultOf<()> {
        valid(id)?;
        record.write_to(&self.runs()?.join(id))
    }
}
