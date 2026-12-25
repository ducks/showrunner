//! Align observations by stable IDs; compare orders only among surviving IDs.
use super::*;
use std::fmt::Write;
/// A single identified difference. Before/after are projections, not patches.
#[derive(Clone, Debug, Serialize)]
pub struct Difference {
    pub category: String,
    pub key: String,
    pub change: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
}
/// First unequal observation in the documented comparison order.
#[derive(Clone, Debug, Serialize)]
pub struct Divergence {
    pub phase: String,
    pub scene: Option<SceneId>,
    pub event: Option<EventId>,
    pub character: Option<CharacterId>,
    pub detail: String,
}
/// Artifact equality and provenance are independent of semantic changes.
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub left: String,
    pub right: String,
    pub schema_version: u32,
    pub inputs_match: bool,
    pub engine_identity_match: bool,
    pub configuration_match: bool,
    pub artifacts_match: bool,
    pub changes: Vec<Difference>,
    pub identical_artifacts: Vec<String>,
    pub first_divergence: Option<Divergence>,
    pub narrative_match: Option<bool>,
    pub trace_match: bool,
}
impl Comparison {
    pub fn different(&self) -> bool {
        self.left != self.right
    }
    fn add(&mut self, category: &str, key: &str, a: Option<&Value>, b: Option<&Value>) {
        if a == b {
            return;
        }
        self.changes.push(Difference {
            category: category.into(),
            key: key.into(),
            change: if a.is_none() {
                "added"
            } else if b.is_none() {
                "removed"
            } else {
                "changed"
            }
            .into(),
            before: a.cloned(),
            after: b.cloned(),
        })
    }
    fn fields(&mut self, category: &str, a: &Value, b: &Value) {
        for change in trace::changes(a, b) {
            self.add(
                category,
                &change.path.join("/"),
                change.before.as_ref(),
                change.after.as_ref(),
            )
        }
    }
    fn mapping(
        &mut self,
        category: &str,
        a: &BTreeMap<String, Value>,
        b: &BTreeMap<String, Value>,
    ) {
        for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
            self.add(category, key, a.get(key), b.get(key))
        }
    }
    fn order(&mut self, category: &str, key: &str, a: &[String], b: &[String]) {
        let left: BTreeSet<_> = a.iter().collect();
        let right: BTreeSet<_> = b.iter().collect();
        let shared = |list: &[String]| {
            list.iter()
                .filter(|x| left.contains(x) && right.contains(x))
                .cloned()
                .collect::<Vec<_>>()
        };
        self.add(
            category,
            key,
            Some(&json!(shared(a))),
            Some(&json!(shared(b))),
        )
    }
    /// Compact human-readable report. Use JSON for complete payloads.
    pub fn summary(&self, stat: bool) -> String {
        if !self.different() {
            return "Identical productions. No differences.".into();
        }
        let mut out = format!(
            "Production comparison  {} → {}\n",
            &self.left[..12],
            &self.right[..12]
        );
        let status = |v| if v { "same" } else { "different" };
        let _ = writeln!(
            out,
            "Engine identity {} · inputs {} · settings {} · narrative {} · artifacts {}",
            status(self.engine_identity_match),
            status(self.inputs_match),
            status(self.configuration_match),
            self.narrative_match.map_or("unavailable", status),
            status(self.artifacts_match)
        );
        if let Some(d) = &self.first_divergence {
            let _ = write!(out, "First semantic divergence in {}", d.phase);
            if let Some(s) = &d.scene {
                let _ = write!(out, " / scene {s}");
            }
            if let Some(e) = &d.event {
                let _ = write!(out, " / event {e}");
            }
            if let Some(w) = &d.character {
                let _ = write!(out, " / character {w}");
            }
            let _ = writeln!(out, "\n  {}", d.detail);
        } else {
            out += if self.narrative_match.is_none() {
                "No aligned divergence before failure. Full results unavailable.\n"
            } else {
                "No observed semantic divergence.\n"
            }
        }
        let mut totals = BTreeMap::new();
        for d in &self.changes {
            *totals.entry((&d.category, &d.change)).or_insert(0usize) += 1;
            if !stat {
                let _ = write!(out, "{} {} {}", d.category, d.key, d.change);
                if !matches!(d.category.as_str(), "artifact" | "input") {
                    let short = |v: &Option<Value>| {
                        let s = v.as_ref().map_or_else(|| "—".into(), Value::to_string);
                        if s.chars().count() > 200 {
                            format!("{}…", s.chars().take(200).collect::<String>())
                        } else {
                            s
                        }
                    };
                    let _ = write!(out, "  {} → {}", short(&d.before), short(&d.after));
                }
                out.push('\n')
            }
        }
        if stat {
            for ((category, action), count) in totals {
                let _ = writeln!(out, "{category} {action}  {count}");
            }
        }
        let _ = write!(
            out,
            "Identical artifacts  {}",
            self.identical_artifacts.len()
        );
        out
    }
}
#[derive(Default)]
struct Structure {
    scenes: BTreeMap<String, Value>,
    events: BTreeMap<String, Value>,
    dialogue: BTreeMap<String, Value>,
    presentation: Vec<String>,
    story: Vec<String>,
    order: BTreeMap<String, Vec<String>>,
    ticks: BTreeMap<String, Value>,
}
fn structure(doc: &Value) -> Structure {
    let mut result = Structure::default();
    let mut chronological = vec![];
    for s in doc["production"]["scenes"].as_array().into_iter().flatten() {
        let id = s["id"].as_str().unwrap_or_default().to_owned();
        result.presentation.push(id.clone());
        chronological.push((s["at"].as_u64(), id.clone()));
        result.ticks.insert(id.clone(), s["at"].clone());
        result.dialogue.insert(id.clone(), s["text"].clone());
        let mut header = s.clone();
        if let Some(map) = header.as_object_mut() {
            for k in ["events", "text", "at"] {
                map.remove(k);
            }
        }
        result.scenes.insert(id.clone(), header);
        for e in s["events"].as_array().into_iter().flatten() {
            let key = e["id"].as_str().unwrap_or_default().to_owned();
            result
                .order
                .entry(id.clone())
                .or_default()
                .push(key.clone());
            result
                .events
                .insert(key, json!({"scene":id,"action":e["action"]}));
        }
    }
    chronological.sort();
    result.story = chronological.into_iter().map(|(_, id)| id).collect();
    result
}
fn observation(row: &TraceEvent) -> Value {
    json!([
        row.phase,
        row.source.as_ref().map(|s| (&s.scene, s.at)),
        row.step,
        row.changes
    ])
}
fn event_id(t: &TraceEvent) -> Option<&EventId> {
    match &t.step {
        Step::Event { event, .. } => Some(&event.id),
        Step::Reveal { event, .. } => Some(event),
        _ => None,
    }
}
fn divergence(a: &Record, b: &Record, x: &Structure, y: &Structure) -> Option<Divergence> {
    let general = |phase: &str, detail: &str| Divergence {
        phase: phase.into(),
        scene: None,
        event: None,
        character: None,
        detail: detail.into(),
    };
    if a.initial != b.initial {
        return Some(general(
            "initial",
            "Initial states differ or one was unavailable",
        ));
    }
    let rows = |t: &&TraceEvent| t.phase != Phase::Compilation;
    let mut left = a.trace.iter().filter(rows);
    let mut right = b.trace.iter().filter(rows);
    loop {
        let (l, r) = (left.next(), right.next());
        let Some(row) = r.or(l) else { break };
        let mut detail = None;
        if let (Some(u), Some(v)) = (l, r)
            && matches!(u.step, Step::Entered)
            && matches!(v.step, Step::Entered)
            && let (Some(i), Some(j)) = (&u.source, &v.source)
            && i.scene == j.scene
            && a.manifest.success
            && b.manifest.success
        {
            let id = &i.scene.0;
            if x.ticks.get(id) != y.ticks.get(id) {
                detail = Some("Story tick changed")
            } else if x.scenes.get(id) != y.scenes.get(id) {
                detail = Some("Scene definition changed")
            } else if x.dialogue.get(id) != y.dialogue.get(id) {
                detail = Some("Scene text changed")
            }
        }
        if detail.is_some() || l.map(observation) != r.map(observation) {
            let chosen = if let Some(u) = l
                && (event_id(u).is_some_and(|k| !y.events.contains_key(&k.0))
                    || u.source
                        .as_ref()
                        .is_some_and(|s| !y.scenes.contains_key(&s.scene.0)))
            {
                u
            } else {
                row
            };
            let mut d = general(
                match chosen.phase {
                    Phase::Story => "story",
                    Phase::Presentation => "presentation",
                    _ => "compilation",
                },
                detail.unwrap_or("Recorded actions, checks or effects differ"),
            );
            d.scene = chosen.source.as_ref().map(|s| s.scene.clone());
            d.event = event_id(chosen).cloned();
            d.character = chosen.character().cloned();
            return Some(d);
        }
    }
    if a.manifest.success != b.manifest.success {
        return Some(general("compilation", "One attempt failed"));
    }
    if a.manifest.narrative_digest != b.manifest.narrative_digest {
        return Some(general(
            "result",
            "Compiled narrative differs outside aligned trace steps",
        ));
    }
    None
}
fn diagnostics(record: &Record) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    let mut counts = BTreeMap::new();
    for d in &record.diagnostics {
        let key = ["severity", "code", "scene", "event", "character"]
            .iter()
            .filter_map(|k| d[k].as_str())
            .collect::<Vec<_>>()
            .join("/");
        let n = counts.entry(key.clone()).or_insert(0usize);
        *n += 1;
        out.insert(format!("{key}/{n}"), d.clone());
    }
    out
}
/// Compare verified schema-1 records. This function never invokes the compiler.
pub fn compare(a: &Record, b: &Record) -> Comparison {
    let (l, r) = (&a.manifest, &b.manifest);
    let mut d = Comparison {
        left: l.id.clone(),
        right: r.id.clone(),
        schema_version: l.schema_version,
        inputs_match: l.input_digest == r.input_digest,
        engine_identity_match: l.engine_digest == r.engine_digest,
        configuration_match: l.execution_digest == r.execution_digest,
        artifacts_match: l.artifacts == r.artifacts,
        changes: vec![],
        identical_artifacts: vec![],
        first_divergence: None,
        narrative_match: (l.success && r.success).then(|| l.narrative_digest == r.narrative_digest),
        trace_match: l.trace_digest == r.trace_digest,
    };
    d.add(
        "status",
        "success",
        Some(&json!(l.success)),
        Some(&json!(r.success)),
    );
    d.fields("engine", &json!(l.engine), &json!(r.engine));
    d.fields("metadata", &json!(l.metadata), &json!(r.metadata));
    d.fields("execution", &json!(l.execution), &json!(r.execution));
    d.fields("input", &json!(l.inputs), &json!(r.inputs));
    d.fields("artifact", &json!(l.artifacts), &json!(r.artifacts));
    d.identical_artifacts = l
        .artifacts
        .iter()
        .filter(|(k, v)| r.artifacts.get(*k) == Some(v))
        .map(|(k, _)| k.clone())
        .collect();
    d.fields("initial", &json!(a.initial), &json!(b.initial));
    d.mapping("diagnostic", &diagnostics(a), &diagnostics(b));
    let left = narrative(&a.artifacts)
        .expect("validated record")
        .unwrap_or_default();
    let right = narrative(&b.artifacts)
        .expect("validated record")
        .unwrap_or_default();
    let x = structure(&left);
    let y = structure(&right);
    d.first_divergence = divergence(a, b, &x, &y);
    if l.success && r.success {
        d.fields("final", &left["state"], &right["state"]);
        d.mapping("scene", &x.scenes, &y.scenes);
        d.mapping("event", &x.events, &y.events);
        d.order("order", "presentation", &x.presentation, &y.presentation);
        d.order("order", "story", &x.story, &y.story);
        for id in x.scenes.keys().filter(|id| y.scenes.contains_key(*id)) {
            d.add("dialogue", id, x.dialogue.get(id), y.dialogue.get(id));
            d.add("chronology", id, x.ticks.get(id), y.ticks.get(id));
            if let (Some(first), Some(second)) = (x.order.get(id), y.order.get(id)) {
                d.order("event_order", id, first, second)
            }
        }
        let mut p = left["production"].clone();
        let mut q = right["production"].clone();
        for doc in [&mut p, &mut q] {
            if let Some(map) = doc.as_object_mut() {
                map.remove("scenes");
            }
        }
        d.fields("production", &p, &q);
    }
    let effects = |rec: &Record| {
        rec.trace
            .iter()
            .filter_map(|t| {
                event_id(t).map(|id| (format!("{:?}/{id}", t.phase), json!(&t.changes)))
            })
            .collect()
    };
    d.mapping("effect", &effects(a), &effects(b));
    d
}
