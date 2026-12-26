use super::*;
#[derive(Debug, Serialize)]
pub struct Section {
    pub classification: String,
    pub source: String,
    pub content: Value,
}
#[derive(Debug, Serialize)]
pub struct Bundle {
    pub revision: String,
    pub sections: Vec<Section>,
    pub omitted: Vec<String>,
    pub bytes: usize,
}
fn display(value: &Value) -> String {
    match value {
        Value::String(t) => t.clone(),
        Value::Array(a) if a.is_empty() => "None recorded.".into(),
        Value::Array(a) => a.iter().map(display).collect::<Vec<_>>().join(", "),
        _ => value.to_string(),
    }
}
impl Bundle {
    pub fn markdown(&self) -> String {
        let mut out = format!("# Writing context\n\nRevision {}\n", self.revision);
        for s in &self.sections {
            out += &format!("\n## {} · {}\n\n", s.classification, s.source);
            if let Some(t) = s.content.as_str() {
                out += t;
                out += "\n"
            } else if let Some(object) = s.content.as_object() {
                if object.is_empty() {
                    out += "None recorded.\n"
                }
                for (key, v) in object {
                    if let Some(fields) = v.as_object() {
                        if fields.is_empty() {
                            out += &format!("- **{key}** None recorded.\n")
                        }
                        for (name, value) in fields {
                            out += &format!("- **{key} · {name}** {}\n", display(value));
                        }
                    } else {
                        out += &format!("- **{key}** {}\n", display(v));
                    }
                }
            } else if let Some(values) = s.content.as_array() {
                if values.is_empty() {
                    out += "None recorded.\n"
                }
                for v in values {
                    out += &format!("- {}\n", display(v));
                }
            } else {
                out += &format!("~~~json\n{}~~~\n", crate::json(&s.content))
            }
        }
        for src in &self.omitted {
            out += &format!("\n**Omitted** {src}\n")
        }
        out
    }
}
impl Room {
    /// IDs identify development entities. Use review for the whole room or production:ID.
    /// Budget counts compact UTF-8 section JSON, excluding the envelope and omission list.
    pub fn context(&self, focus: &str, limit: usize) -> ResultOf<Bundle> {
        let mut out = Bundle {
            revision: self.revision.clone(),
            sections: vec![],
            omitted: vec![],
            bytes: 0,
        };
        let mut add = |class: &str, source: String, content: Value| {
            let s = Section {
                classification: class.into(),
                source,
                content,
            };
            let size = serde_json::to_vec(&s).unwrap().len();
            if size <= limit - out.bytes {
                out.bytes += size;
                out.sections.push(s)
            } else {
                out.omitted.push(format!("{} · {}", class, s.source))
            }
        };
        let all = focus == "review";
        let run = focus.strip_prefix("production:");
        let mut ids = BTreeSet::new();
        for e in self.docs.values().filter(|e| all || e.kind == Series) {
            ids.insert(e.id.as_str());
        }
        if !all && run.is_none() {
            let main = self.get(focus)?;
            ids.insert(focus);
            for e in self.docs.values() {
                if e.scene.as_deref() == Some(focus)
                    || e.episode.as_deref() == Some(focus)
                    || e.season.as_deref() == Some(focus)
                    || main.kind == Character
                        && e.kind == Relationship
                        && e.cast().any(|s| s == focus)
                    || main.kind == Series && matches!(e.kind, Season | World)
                {
                    ids.insert(&e.id);
                }
            }
            // Follow explicit planning dependencies only. Never infer facts from profiles.
            let mut todo: Vec<_> = ids.iter().copied().collect();
            while let Some(id) = todo.pop() {
                if let Some(e) = self.docs.get(id) {
                    for (r, _) in e.references() {
                        if ids.insert(r) {
                            todo.push(r)
                        }
                    }
                }
            }
            let related = ids.clone();
            for e in self.docs.values() {
                if e.kind == Relationship && e.cast().all(|x| related.contains(x.as_str()))
                    || matches!(e.kind, Note | Proposal | Item)
                        && (e.target.as_deref().is_some_and(|t| related.contains(t))
                            || e.links.iter().any(|x| related.contains(x.as_str()))
                            || e.cast().any(|x| related.contains(x.as_str()))
                            || e.location.as_deref().is_some_and(|x| related.contains(x)))
                {
                    ids.insert(&e.id);
                }
            }
        }
        let mut selected: Vec<_> = ids.iter().filter_map(|id| self.docs.get(*id)).collect();
        selected.sort_by_key(|e| (e.id != focus, e.kind, e.order, &e.id));
        for e in &selected {
            if !e.constraints.is_empty() {
                add(
                    "Author constraints",
                    format!("development/{}.toml", e.id),
                    json!(e.constraints),
                )
            }
        }
        if let Some(id) = run {
            let r = self.open(id)?;
            add(
                "Production observation",
                format!("productions/{id}/manifest.json"),
                json!(r.manifest()),
            );
            add(
                "Compiler diagnostics",
                format!("productions/{id}/diagnostics.json"),
                json!(r.diagnostics()),
            );
            if r.manifest().success {
                add(
                    "Recorded final state",
                    format!("productions/{id}/trace"),
                    json!(r.state(Boundary::Final)?),
                );
            }
        } else if self.docs.get(focus).is_some_and(|e| e.kind == Scene) {
            match self
                .capture()
                .and_then(|r| r.state(Boundary::Before(focus)))
            {
                Ok(s) => {
                    add(
                        "World truth at entry · author only",
                        "Series.toml".into(),
                        json!(s.facts),
                    );
                    add("Audience at entry", "Series.toml".into(), json!(s.audience));
                    for (id, p) in s.people {
                        if self.get(focus)?.characters.contains(&id.0) {
                            add(
                                "Character at entry",
                                format!("Series.toml#{}", id),
                                json!(p),
                            )
                        }
                    }
                }
                Err(_) => add(
                    "State unavailable",
                    "Series.toml".into(),
                    json!("No verified scene entry state. Check scene ID and continuity."),
                ),
            }
        }
        for e in selected {
            let class = match e.kind {
                Note => "Editorial observation",
                Proposal => "Creative proposal",
                Item if e.status == Status::Unused => "Unused material",
                Item => "Room material",
                _ => "Author intent",
            };
            // Constraints were budgeted separately, ahead of every other section.
            let mut content = json!(e);
            if let Some(fields) = content.as_object_mut() {
                fields.remove("constraints");
            }
            add(class, format!("development/{}.toml", e.id), content);
            let md = self.body(&e.id, "md");
            if !md.is_empty() {
                add(class, format!("development/{}.md", e.id), json!(md))
            }
        }
        Ok(out)
    }
}
