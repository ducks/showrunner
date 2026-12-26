//! A deterministic compiler for annotated Fountain scenes.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::Path,
};
pub mod analysis;
pub mod generation;
pub mod planner;
pub mod record;
pub mod render;
pub mod room;
macro_rules! ids {
    ($($id:ident),*) => {$(
        #[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
        #[serde(try_from = "String")]
        pub struct $id(pub String);

        impl TryFrom<String> for $id {
            type Error = String;
            fn try_from(s: String) -> Result<Self, String> {
                let valid = s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c));
                if s.is_empty() || s.len() > 96 || !valid {
                    Err(format!("Invalid {} {s:?}", stringify!($id)))
                } else {
                    Ok(Self(s))
                }
            }
        }
        impl fmt::Display for $id {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    )*}
}
ids!(
    CharacterId,
    LocationId,
    EpisodeId,
    SceneId,
    FactId,
    EventId,
    WorldId,
    ObjectId,
    ThreadId,
    VariantId
);
pub mod state;
pub use state::*;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Production {
    #[serde(default)]
    pub facts: BTreeMap<FactId, bool>,
    #[serde(default)]
    pub author: BTreeMap<FactId, String>,
    #[serde(default)]
    pub canon: BTreeSet<FactId>,
    #[serde(default)]
    pub objects: BTreeMap<ObjectId, CharacterId>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
    #[serde(default)]
    pub outcomes: Vec<Condition>,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub pitch: String,
    #[serde(default)]
    pub deferred: BTreeSet<ThreadId>,
    #[serde(default)]
    pub target_seconds: Option<u64>,
    #[serde(default)]
    pub allow: BTreeSet<String>,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub planning: Option<planner::Problem>,
    pub schema: u32,
    pub title: String,
    pub locations: Vec<LocationId>,
    pub characters: Vec<Character>,
    #[serde(deserialize_with = "scene_offsets")]
    pub scenes: Vec<Scene>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub id: CharacterId,
    #[serde(default = "host")]
    pub world: WorldId,
    #[serde(default)]
    pub knows: BTreeSet<FactId>,
    #[serde(default)]
    pub beliefs: BTreeMap<FactId, Belief>,
    #[serde(default)]
    pub goals: BTreeSet<String>,
    pub name: String,
    pub location: LocationId,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub traits: BTreeMap<String, u8>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: SceneId,
    pub episode: EpisodeId,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub requires: Vec<Condition>,
    #[serde(default)]
    pub ensures: Vec<Condition>,
    #[serde(skip)]
    pub line: usize,
    #[serde(default)]
    pub season: Option<u16>,
    #[serde(default)]
    pub act: String,
    #[serde(default)]
    pub storyline: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub depends: Vec<SceneId>,
    #[serde(default)]
    pub min_gap: Option<usize>,
    #[serde(default)]
    pub max_gap: Option<usize>,
    #[serde(default)]
    pub variants: BTreeMap<VariantId, generation::Variant>,
    pub at: u64,
    pub location: LocationId,
    pub cast: Vec<CharacterId>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub seconds: u32,
    #[serde(default)]
    pub intent: String,
}
#[derive(Debug, Serialize, Clone)]
pub struct Diagnostic {
    pub code: &'static str,
    pub event: Option<EventId>,
    pub character: Option<CharacterId>,
    pub fact: Option<FactId>,
    pub discovery: Option<(EpisodeId, SceneId, EventId)>,
    pub severity: &'static str,
    pub message: String,
    pub file: String,
    pub line: usize,
    pub scene: Option<SceneId>,
    pub episode: Option<EpisodeId>,
    pub suggestion: String,
}
pub type ResultOf<T> = Result<T, Box<Diagnostic>>;
pub fn error(code: &'static str, message: impl ToString) -> Box<Diagnostic> {
    Box::new(Diagnostic {
        code,
        event: None,
        character: None,
        fact: None,
        discovery: None,
        severity: "error",
        message: message.to_string(),
        file: "Series.toml".into(),
        line: 1,
        scene: None,
        episode: None,
        suggestion: "Check the declaration and its references.".into(),
    })
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{}[{}]: {}\n  {}:{}",
            self.severity, self.code, self.message, self.file, self.line
        )?;
        if let (Some(e), Some(s)) = (&self.episode, &self.scene) {
            write!(f, " · {e} / {s}")?
        }
        if let Some(id) = &self.event {
            write!(f, " / {id}")?
        }
        if let Some((ep, s, e)) = &self.discovery {
            write!(f, "\n  Authored discovery in {ep} / {s} / {e}")?
        }
        write!(f, "\n  {}", self.suggestion)
    }
}
pub fn read(root: &Path, file: &str) -> ResultOf<String> {
    read_exact_text(root, file).map(|s| s.replace("\r\n", "\n"))
}
fn read_exact_text(root: &Path, file: &str) -> ResultOf<String> {
    let path = root.join(file);
    if Path::new(file)
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(error("E0005", "Expected a relative source path"));
    }
    fs::read_to_string(path).map_err(|e| error("E0005", format!("{file}: {e}")))
}
fn scene_offsets<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Scene>, D::Error> {
    let scenes = Vec::<toml::Spanned<Scene>>::deserialize(d)?;
    Ok(scenes
        .into_iter()
        .map(|item| {
            let offset = item.span().start;
            let mut s = item.into_inner();
            s.line = offset;
            s
        })
        .collect())
}
pub fn parse(src: &str) -> ResultOf<Production> {
    let mut p: Production = toml::from_str(src).map_err(|e: toml::de::Error| {
        let mut d = error("E0005", e.message());
        if let Some(span) = e.span() {
            d.line = 1 + src.as_bytes()[..span.start]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
        }
        d
    })?;
    if p.schema != 1 || p.title.trim().is_empty() || p.scenes.is_empty() {
        return Err(error(
            "E0005",
            "Expected schema 1, a title and at least one scene",
        ));
    }
    let breaks: Vec<_> = src.match_indices('\n').map(|(i, _)| i).collect();
    for scene in &mut p.scenes {
        scene.line = 1 + breaks.partition_point(|i| *i < scene.line);
    }
    Ok(p)
}
pub fn load(root: &Path) -> ResultOf<Production> {
    resolve_inputs(|path| read_exact_text(root, path))
}
fn resolve_inputs(mut read_file: impl FnMut(&str) -> ResultOf<String>) -> ResultOf<Production> {
    let mut p = parse(&read_file("Series.toml")?.replace("\r\n", "\n"))?;
    for s in &mut p.scenes {
        for v in s.variants.values_mut() {
            if let Some(file) = &v.approved {
                if !file.starts_with("approved/") {
                    return Err(error("E0005", "Locked lines belong under approved/"));
                }
                v.content = Some(read_file(file)?);
            }
        }
        if let Some(file) = &s.source {
            if !s.text.is_empty() {
                return Err(error("E0005", "Choose text or source"));
            }
            s.text = read_file(file)?.replace("\r\n", "\n");
        }
    }
    Ok(p)
}
fn unique<'a, T: Ord + fmt::Display + 'a>(ids: impl Iterator<Item = &'a T>) -> ResultOf<()> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(error("E0003", format!("Duplicate ID {id}")));
        }
    }
    Ok(())
}
pub fn resolve(p: &Production) -> ResultOf<()> {
    unique(p.locations.iter())?;
    unique(p.characters.iter().map(|c| &c.id))?;
    unique(p.scenes.iter().map(|s| &s.id))?;
    for c in &p.characters {
        if !p.locations.contains(&c.location) {
            return Err(error("E0002", format!("Unknown location {}", c.location)));
        }
        if c.traits.values().any(|v| *v > 100) {
            return Err(error("E0005", "Traits must be in 0..100"));
        }
    }
    let mut episodes = BTreeMap::new();
    for s in &p.scenes {
        if episodes
            .insert(&s.episode, s.season)
            .is_some_and(|old| old != s.season)
        {
            return Err(context(
                error("E0005", "Episode belongs to multiple seasons"),
                s,
            ));
        }
        if !p.locations.contains(&s.location) {
            return Err(context(
                error("E0002", format!("Unknown location {}", s.location)),
                s,
            ));
        }
        unique(s.cast.iter())?;
        for id in &s.cast {
            if !p.characters.iter().any(|c| c.id == *id) {
                return Err(context(
                    error("E0001", format!("Unknown character {id}")),
                    s,
                ));
            }
        }
    }
    Ok(())
}
#[derive(Debug, Serialize)]
pub struct Compiled {
    pub production: Production,
    pub state: State,
    pub selections: generation::Lock,
    pub warnings: Vec<Diagnostic>,
}
pub fn compile(p: Production) -> ResultOf<Compiled> {
    compile_observed(p, None)
}
fn compile_observed(mut p: Production, log: Option<&mut record::Recorder>) -> ResultOf<Compiled> {
    resolve(&p)?;
    if let Some(problem) = &p.planning {
        problem.validate(&p)?
    }
    p.locations.sort();
    p.relationships
        .sort_by(|a, b| (&a.source, &a.target).cmp(&(&b.source, &b.target)));
    for s in &mut p.scenes {
        s.cast.sort();
        s.depends.sort();
    }
    if let Some(problem) = &mut p.planning {
        problem.storylets.sort_by(|a, b| a.id.cmp(&b.id))
    }

    p.characters.sort_by(|a, b| a.id.cmp(&b.id));
    analysis::dependencies(&p)?;
    let state = state::replay_observed(&p, None, log).map_err(|mut d| {
        if let (Some(w), Some(f)) = (&d.character, &d.fact) {
            if let Some(actor) = p.characters.iter().find(|c| c.id == *w) {
                d.message = format!("{} does not know {f} yet", actor.name)
            }
            d.discovery = p
                .scenes
                .iter()
                .flat_map(|s| s.events.iter().map(move |e| (s, e)))
                .filter(|(_, e)| matches!(&e.action,Action::Learn{who,fact} if who==w&&fact==f))
                .min_by_key(|(s, _)| s.at)
                .map(|(s, e)| (s.episode.clone(), s.id.clone(), e.id.clone()));
        }
        d
    })?;
    let selections = generation::expand(&mut p)?;
    Ok(Compiled {
        selections,
        warnings: analysis::lint(&p, &state),
        production: p,
        state,
    })
}
pub fn json(v: &impl Serialize) -> String {
    serde_json::to_string_pretty(v).expect("serializable narrative value") + "\n"
}
