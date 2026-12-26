//! Optional writers' room. Creative intent only enters formal state through Series.toml.
use crate::{
    ResultOf, error,
    record::{Boundary, Options, Record},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
mod context;
mod store;
pub mod workflows;
use Kind::*;
pub use context::{Bundle, Section};

fn problem(message: impl ToString) -> Box<crate::Diagnostic> {
    let mut d = error("E0800", message);
    d.file = "development".into();
    d.suggestion = "Review the development files and reload the current revision.".into();
    d
}
fn valid(id: &str) -> ResultOf<()> {
    crate::SceneId::try_from(id.to_string()).map_err(problem)?;
    let lower = id.to_ascii_lowercase();
    if (lower.len() == 4
        && (lower.starts_with("com") || lower.starts_with("lpt"))
        && lower.as_bytes()[3].is_ascii_digit())
        || matches!(lower.as_str(), "con" | "nul" | "aux" | "prn" | "review")
    {
        return Err(problem("Reserved ID"));
    }
    Ok(())
}

#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum,
)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Series,
    Character,
    Relationship,
    Location,
    Organization,
    Object,
    World,
    Season,
    Episode,
    Plot,
    Beat,
    Scene,
    Item,
    Note,
    Proposal,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    #[default]
    Draft,
    Planned,
    Written,
    Established,
    Open,
    Discussion,
    Accepted,
    Resolved,
    Rejected,
    Deferred,
    Proposed,
    Superseded,
    Unused,
}

/// One creative document. Freeform fields live in details, including motivation,
/// voice, conflicting_objectives, observation, rationale and author.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Entity {
    pub kind: Kind,
    pub id: String,
    #[serde(default)]
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub setups: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<String>,
    /// Proposal to replace one key in the target's details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Change>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub details: BTreeMap<String, String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub field: String,
    pub value: String,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize, clap::Args)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Filter {
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
/// Snapshot of creative material, independent of successful compilation.
#[derive(Debug, Clone)]
pub struct Room {
    root: PathBuf,
    docs: BTreeMap<String, Entity>,
    files: BTreeMap<String, String>,
    revision: String,
}
impl Entity {
    fn cast(&self) -> impl Iterator<Item = &String> {
        self.characters.iter().chain(
            self.source
                .iter()
                .chain(&self.target)
                .filter(|_| self.kind == Relationship),
        )
    }
    fn deps(&self) -> impl Iterator<Item = &String> {
        self.depends_on.iter().chain(&self.setups)
    }
    fn references(&self) -> Vec<(&str, Option<Kind>)> {
        let mut refs = vec![];
        for (field, kind) in [
            (&self.season, Some(Season)),
            (&self.episode, Some(Episode)),
            (&self.plot, Some(Plot)),
            (&self.scene, Some(Scene)),
            (&self.location, Some(Location)),
            (&self.source, Some(Character)),
            (
                &self.target,
                (self.kind == Relationship).then_some(Character),
            ),
        ] {
            if let Some(s) = field {
                refs.push((s.as_str(), kind))
            }
        }
        refs.extend(
            self.characters
                .iter()
                .map(|s| (s.as_str(), Some(Character))),
        );
        refs.extend(self.deps().map(|s| (s.as_str(), Some(self.kind))));
        refs.extend(self.links.iter().map(|s| (s.as_str(), None)));
        refs
    }
    fn shape(&self) -> ResultOf<()> {
        use Status::*;
        valid(&self.id)?;
        if self.source.is_some() && self.kind != Relationship {
            return Err(problem("source belongs to a directed relationship"));
        }
        let ok = match self.kind {
            Relationship
                if self.source.is_none() || self.target.is_none() || self.source == self.target =>
            {
                false
            }
            Proposal => {
                self.target.is_some()
                    && self
                        .change
                        .as_ref()
                        .is_some_and(|c| !c.field.trim().is_empty())
                    && matches!(
                        self.status,
                        Draft | Proposed | Accepted | Rejected | Deferred | Superseded
                    )
            }
            Note => matches!(
                self.status,
                Open | Discussion | Accepted | Resolved | Rejected | Deferred
            ),
            _ => matches!(
                self.status,
                Draft | Planned | Established | Written | Unused | Deferred
            ),
        };
        if !ok || self.kind != Proposal && self.change.is_some() {
            return Err(problem(format!(
                "Invalid {:?} fields or status for {}",
                self.kind, self.id
            )));
        }
        Ok(())
    }
}

impl Room {
    pub fn revision(&self) -> &str {
        &self.revision
    }
    pub fn get(&self, id: &str) -> ResultOf<&Entity> {
        self.docs
            .get(id)
            .ok_or_else(|| problem(format!("Unknown entity {id}")))
    }
    pub fn search(&self, q: &Filter) -> Vec<&Entity> {
        self.docs
            .values()
            .filter(|e| {
                q.kind.is_none_or(|k| k == e.kind)
                    && q.status.as_ref().is_none_or(|s| json!(e.status) == *s)
                    && q.character.as_ref().is_none_or(|s| {
                        e.cast().any(|x| x == s) || e.target.as_ref() == Some(s) || e.id == *s
                    })
                    && q.tag.as_ref().is_none_or(|s| e.tags.contains(s))
                    && [
                        (&q.season, &e.season),
                        (&q.episode, &e.episode),
                        (&q.location, &e.location),
                        (&q.target, &e.target),
                    ]
                    .iter()
                    .all(|(a, b)| a.is_none() || a == b)
                    && q.text.as_ref().is_none_or(|s| {
                        format!(
                            "{} {} {}",
                            self.files[&format!("{}.toml", e.id)],
                            self.body(&e.id, "md"),
                            self.body(&e.id, "fountain")
                        )
                        .to_lowercase()
                        .contains(&s.to_lowercase())
                    })
            })
            .collect()
    }
    pub fn body(&self, id: &str, ext: &str) -> &str {
        self.files
            .get(&format!("{id}.{ext}"))
            .map_or("", String::as_str)
    }
    pub fn document(&self, id: &str) -> ResultOf<Value> {
        Ok(json!({"entity":self.get(id)?,"markdown":self.body(id,"md"),"revision":self.revision}))
    }
    /// Both directions are separate rows of this sparse matrix.
    pub fn matrix(&self, who: Option<&str>) -> Value {
        let mut rows = BTreeMap::<&str, BTreeMap<&str, Vec<&Entity>>>::new();
        for r in self
            .docs
            .values()
            .filter(|e| e.kind == Relationship && who.is_none_or(|s| e.cast().any(|x| x == s)))
        {
            rows.entry(r.source.as_deref().unwrap())
                .or_default()
                .entry(r.target.as_deref().unwrap())
                .or_default()
                .push(r);
        }
        json!(rows)
    }
    pub fn outline(&self, id: &str) -> ResultOf<Vec<&Entity>> {
        if self.get(id)?.kind != Episode {
            return Err(problem("Expected episode ID"));
        }
        let mut out: Vec<_> = self
            .docs
            .values()
            .filter(|e| e.episode.as_deref() == Some(id) && matches!(e.kind, Plot | Beat | Scene))
            .collect();
        out.sort_by_key(|e| (e.kind, e.order.unwrap_or(i32::MAX), &e.id));
        Ok(out)
    }
    pub fn validate(&self) -> Vec<String> {
        let mut issues = vec![];
        let mut pending = BTreeMap::new();
        for e in self.docs.values() {
            for (s, k) in e.references() {
                if !self
                    .docs
                    .get(s)
                    .is_some_and(|t| k.is_none_or(|want| want == t.kind))
                {
                    let expected = k
                        .map(|kind| format!("{kind:?}"))
                        .unwrap_or_else(|| "entity".into());
                    issues.push(format!(
                        "{} references missing or mistyped {expected} {s}",
                        e.id
                    ))
                }
            }
            if e.kind == Beat
                && let Some(scene) = e.scene.as_ref().and_then(|s| self.docs.get(s))
                && scene.episode != e.episode
            {
                issues.push(format!("{} and {} have different episodes", e.id, scene.id))
            }
            if e.kind == Proposal
                && let Some(target) = e.target.as_ref().and_then(|id| self.docs.get(id))
                && matches!(target.kind, Note | Proposal)
            {
                issues.push(format!("{} must target creative material", e.id));
            }
            if e.kind == Beat
                && let Some(plot) = e.plot.as_ref().and_then(|id| self.docs.get(id))
                && plot.episode.is_some()
                && plot.episode != e.episode
            {
                issues.push(format!("{} and {} have different episodes", e.id, plot.id));
            }
            pending.insert(
                &e.id,
                e.deps()
                    .filter(|s| self.docs.contains_key(*s))
                    .collect::<BTreeSet<_>>(),
            );
        }
        while !pending.is_empty() {
            let ready: Vec<_> = pending
                .iter()
                .filter_map(|(k, v)| v.is_empty().then_some(*k))
                .collect();
            if ready.is_empty() {
                issues.push(format!("Dependency cycle blocks {:?}", pending.keys()));
                break;
            }
            for id in ready {
                pending.remove(id);
                for deps in pending.values_mut() {
                    deps.remove(id);
                }
            }
        }
        issues
    }
    pub fn capture(&self) -> ResultOf<Record> {
        Record::from_project(&self.root, false, Options::default())
    }
    pub fn status(&self) -> Value {
        let mut counts = BTreeMap::new();
        for e in self.docs.values() {
            *counts.entry(e.kind).or_insert(0) += 1;
        }
        let unwritten: Vec<_> = self
            .docs
            .values()
            .filter(|e| e.kind == Scene && self.body(&e.id, "fountain").trim().is_empty())
            .map(|e| &e.id)
            .collect();
        let continuity = if self.root.join("Series.toml").exists() {
            match self.capture() {
                Ok(r) => json!({"success":r.manifest().success,"diagnostics":r.diagnostics()}),
                Err(d) => json!({"success":false,"diagnostics":[d]}),
            }
        } else {
            Value::Null
        };
        let conflicts: Vec<_> = self
            .docs
            .values()
            .filter(|e| {
                e.kind == Relationship
                    && e.details
                        .get("conflicting_objectives")
                        .is_some_and(|s| !s.trim().is_empty())
            })
            .map(|e| &e.id)
            .collect();
        json!({
            "revision":self.revision, "counts":counts, "issues":self.validate(),
            "unwritten":unwritten, "continuity":continuity, "conflicting_objectives":conflicts,
            "statuses":self.docs.values().map(|e|(&e.id,e.status)).collect::<BTreeMap<_,_>>()
        })
    }
}

impl Room {
    /// Produce a reviewable compiler fragment. Only an author can add it to Series.toml.
    pub fn fragment(&self, id: &str, at: u64) -> ResultOf<String> {
        let e = self.get(id)?;
        if e.kind != Scene {
            return Err(problem("Expected scene"));
        }
        let episode = e.episode.as_deref().unwrap_or(id);
        let location = e
            .location
            .as_ref()
            .ok_or_else(|| problem("Add a location first"))?;
        let row = json!({"scenes":[{"id":id,"episode":episode,"at":at,"location":location,"cast":e.characters,"seconds":e.seconds.unwrap_or_default(),"source":format!("development/{id}.fountain")}]});
        toml::to_string_pretty(&row).map_err(problem)
    }
    pub fn screenplay(&self, id: &str) -> ResultOf<&str> {
        if self.get(id)?.kind != Scene {
            return Err(problem("Expected scene ID"));
        }
        self.files
            .get(&format!("{id}.fountain"))
            .map(String::as_str)
            .ok_or_else(|| problem("No Fountain draft yet"))
    }
    /// Copy an idea into a separately reviewable proposal.
    pub fn promote(&self, id: &str, new_id: &str, target: &str, field: &str) -> ResultOf<Self> {
        let item = self.get(id)?;
        if item.kind != Item {
            return Err(problem("Expected room item"));
        }
        let text = item
            .details
            .get("text")
            .ok_or_else(|| problem("Add details.text to the item first"))?;
        let doc = json!({"kind":"proposal","status":"proposed","id":new_id,"links":[id],"target":target,"change":{"field":field,"value":text}});
        self.put(&toml::to_string(&doc).map_err(problem)?, None)
    }
}
impl Room {
    pub fn trace_page(&self, id: &str, offset: usize, limit: usize) -> ResultOf<Value> {
        valid(id)?;
        let (events, next) = crate::record::trace_window(&self.runs()?.join(id), offset, limit)?;
        Ok(json!({"events":events,"next":next}))
    }
}
