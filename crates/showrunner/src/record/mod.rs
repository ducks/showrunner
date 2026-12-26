//! Portable records of successful and failed executions.
//!
//! ```
//! use showrunner::record::{Boundary, InputSnapshot, Options, Record, compare};
//! # fn main() -> showrunner::ResultOf<()> {
//! let inputs = InputSnapshot::from_files([("Series.toml".into(),
//!     include_str!("../starter.toml").to_owned())].into(), false)?;
//! let baseline = Record::capture(inputs, Options::default())?;
//! assert!(baseline.manifest().success);
//! assert!(baseline.artifacts().contains_key("short.fountain"));
//! assert_eq!(baseline.state(Boundary::Initial)?, baseline.state(Boundary::Final)?);
//! let repeat = baseline.reproduce()?;
//! assert!(!compare(&baseline, &repeat).different());
//! # Ok(()) }
//! ```
use super::*;
use serde_json::{Value, json};
mod comparison;
mod storage;
mod trace;
pub use comparison::{Comparison, Difference, Divergence, compare};
pub use storage::{InputSnapshot, trace_window, verify};
pub(crate) use trace::Recorder;
pub use trace::{Boundary, Change, Origin, Phase, Step, TraceEvent};

/// Portable relative paths mapped to exact UTF-8 payloads.
pub type Files = BTreeMap<String, String>;
fn invalid(message: impl ToString) -> Box<Diagnostic> {
    let mut d = error("E0700", message);
    d.file = "manifest.json".into();
    d.suggestion = "Check the record format and file integrity.".into();
    d
}
fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}
fn hashes(files: &Files) -> Files {
    files
        .iter()
        .map(|(path, data)| (path.clone(), hash(data)))
        .collect()
}

/// Build-time engine identity. Unknown revision or dirty state is explicit.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Engine {
    pub name: String,
    pub version: String,
    pub revision: Option<String>,
    pub dirty: Option<bool>,
    pub source_digest: String,
}
impl Engine {
    /// No runtime working directory or Git lookup.
    pub fn current() -> Self {
        Self {
            name: env!("CARGO_PKG_NAME").into(),
            version: env!("CARGO_PKG_VERSION").into(),
            revision: option_env!("SR_REVISION").map(String::from),
            dirty: option_env!("SR_DIRTY").map(|v| v == "true"),
            source_digest: env!("SR_SOURCE").into(),
        }
    }
    /// Equality of known clean source identities, not binary attestation.
    pub fn known_clean(&self) -> bool {
        self.revision.is_some() && self.dirty == Some(false)
    }
}
/// Optional editorial labels. None influence the compiler.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub name: Option<String>,
    pub scenario: Option<String>,
    pub series: Option<String>,
    pub season: Option<u16>,
    pub episode: Option<String>,
}
/// Options supplied by the caller. Seed and lock mode come from the snapshot.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub metadata: Metadata,
    pub strict: bool,
}
/// All execution switches supported by capture v1.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Execution {
    pub strict: bool,
    pub locked: bool,
    pub seed: Option<u64>,
    pub algorithm: u32,
}
/// Root index. Digest fields use BLAKE3 in lowercase hexadecimal.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub success: bool,
    pub metadata: Metadata,
    pub engine: Engine,
    pub engine_digest: String,
    pub execution: Execution,
    pub execution_digest: String,
    pub inputs: Files,
    pub input_digest: String,
    pub narrative_digest: Option<String>,
    pub artifacts: Files,
    pub trace_digest: String,
    pub initial_digest: Option<String>,
    pub diagnostics_digest: String,
    pub errors: usize,
    pub warnings: usize,
}
impl Manifest {
    fn identity(&self) -> String {
        let mut body = self.clone();
        body.id.clear();
        hash(&json(&body))
    }
    fn validate_labels(&self) -> ResultOf<()> {
        let m = &self.metadata;
        for label in [&m.name, &m.scenario, &m.episode, &m.series]
            .into_iter()
            .flatten()
        {
            if label.trim().is_empty()
                || label.len() > 240
                || label.chars().any(char::is_control)
                || label.contains(['/', '\\'])
                || matches!(label.as_str(), "." | "..")
            {
                return Err(invalid("Invalid production label"));
            }
        }
        Ok(())
    }
}
/// Read-only captured data. The serialized compiler output is artifacts/production.json.
#[derive(Debug, Clone)]
pub struct Record {
    manifest: Manifest,
    inputs: InputSnapshot,
    trace: Vec<TraceEvent>,
    initial: Option<State>,
    diagnostics: Vec<Value>,
    artifacts: Files,
}
fn lines(trace: &[TraceEvent]) -> String {
    let mut out = String::new();
    for t in trace {
        out.push_str(&serde_json::to_string(t).expect("trace event"));
        out.push('\n')
    }
    out
}
fn narrative(files: &Files) -> ResultOf<Option<Value>> {
    let Some(text) = files.get("production.json") else {
        return Ok(None);
    };
    let doc: Value = serde_json::from_str(text).map_err(invalid)?;
    let mut p = doc["production"].clone();
    let fields = p
        .as_object_mut()
        .ok_or_else(|| invalid("Invalid compiled production"))?;
    for k in [
        "seed",
        "target_seconds",
        "allow",
        "planning",
        "author",
        "pitch",
        "tagline",
    ] {
        fields.remove(k);
    }
    for scene in fields
        .get_mut("scenes")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid("Missing scenes"))?
    {
        let s = scene
            .as_object_mut()
            .ok_or_else(|| invalid("Invalid scene"))?;
        s.remove("source");
        s.remove("variants");
    }
    Ok(Some(json!({"production":p,"state":doc["state"]})))
}
fn narrative_digest(files: &Files, trace: &[TraceEvent]) -> ResultOf<Option<String>> {
    Ok(narrative(files)?.map(|doc| {
        let effects: Vec<_> = trace
            .iter()
            .filter(|e| !e.changes.is_empty())
            .map(|e| (&e.phase, &e.step, &e.changes))
            .collect();
        hash(&json(&(doc, effects)))
    }))
}
impl Record {
    /// Compile only the captured inputs. Compiler errors produce failed records.
    pub fn capture(inputs: InputSnapshot, options: Options) -> ResultOf<Self> {
        Self::capture_as(inputs, options, Engine::current())
    }
    fn capture_as(inputs: InputSnapshot, options: Options, engine: Engine) -> ResultOf<Self> {
        let mut log = Recorder::default();
        log.push(Phase::Compilation, None, Step::Started, None);
        let project = resolve_inputs(|name| inputs.read(name));
        let execution = Execution {
            strict: options.strict,
            locked: inputs.files.contains_key("Series.lock"),
            seed: project.as_ref().ok().map(|p| p.seed),
            algorithm: 1,
        };
        let mut diagnostics = vec![];
        let mut errors = 0;
        let mut warnings = 0;
        let mut artifacts = Files::new();
        let outcome = project
            .and_then(|p| compile_observed(p, Some(&mut log)))
            .and_then(|c| {
                warnings = c.warnings.len();
                diagnostics.extend(c.warnings.iter().map(|w| json!(w)));
                if options.strict && warnings > 0 {
                    return Err(error("E0705", "Strict capture blocked by warnings"));
                }
                if execution.locked {
                    let lock: generation::Lock = serde_json::from_str(&inputs.files["Series.lock"])
                        .map_err(|e| error("E0500", e))?;
                    if json(&lock) != json(&c.selections) {
                        return Err(error(
                            "E0500",
                            "Stale Series.lock. Review changes before running lock.",
                        ));
                    }
                }
                artifacts = render::artifacts(&c);
                Ok(())
            });
        if let Err(d) = outcome {
            errors = 1;
            diagnostics.push(json!(d))
        }
        for index in 0..diagnostics.len() {
            log.push(Phase::Compilation, None, Step::Diagnostic { index }, None)
        }
        let success = errors == 0;
        log.push(
            Phase::Compilation,
            None,
            if success {
                Step::Succeeded
            } else {
                Step::Failed
            },
            None,
        );
        let mut manifest = Manifest {
            schema_version: 1,
            id: String::new(),
            success,
            metadata: options.metadata,
            engine_digest: hash(&json(&engine)),
            engine,
            execution_digest: hash(&json(&execution)),
            execution,
            inputs: hashes(&inputs.files),
            input_digest: inputs.digest(),
            narrative_digest: narrative_digest(&artifacts, &log.events)?,
            artifacts: hashes(&artifacts),
            trace_digest: hash(&lines(&log.events)),
            initial_digest: log.initial.as_ref().map(|s| hash(&json(s))),
            diagnostics_digest: hash(&json(&diagnostics)),
            warnings,
            errors,
        };
        manifest.validate_labels()?;
        manifest.id = manifest.identity();
        Ok(Self {
            manifest,
            inputs,
            trace: log.events,
            initial: log.initial,
            diagnostics,
            artifacts,
        })
    }
    /// Capture from a directory without writing an archive.
    pub fn from_project(root: &Path, locked: bool, options: Options) -> ResultOf<Self> {
        Self::capture(InputSnapshot::load(root, locked)?, options)
    }
    /// Recompile the archived sources with this library build.
    pub fn reproduce(&self) -> ResultOf<Self> {
        Self::capture(
            self.inputs.clone(),
            Options {
                metadata: self.manifest.metadata.clone(),
                strict: self.manifest.execution.strict,
            },
        )
    }
    /// Compare with a fresh capture, including the limits of engine attribution.
    pub fn reproduction(&self, other: &Self) -> Reproduction {
        let a = &self.manifest;
        let b = &other.manifest;
        let ok = a.success && b.success;
        Reproduction {
            original: a.id.clone(),
            reproduction: b.id.clone(),
            original_engine: a.engine.clone(),
            current_engine: b.engine.clone(),
            success: b.success,
            inputs_match: a.input_digest == b.input_digest,
            configuration_match: a.execution == b.execution,
            engine_match: if a.engine != b.engine {
                Some(false)
            } else if a.engine.known_clean() {
                Some(true)
            } else {
                None
            },
            narrative_match: ok.then(|| a.narrative_digest == b.narrative_digest),
            artifacts_match: ok.then(|| a.artifacts == b.artifacts),
            trace_match: a.trace_digest == b.trace_digest,
            diagnostics_match: a.diagnostics_digest == b.diagnostics_digest,
        }
    }
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn inputs(&self) -> &InputSnapshot {
        &self.inputs
    }
    pub fn trace(&self) -> &[TraceEvent] {
        &self.trace
    }
    pub fn diagnostics(&self) -> &[Value] {
        &self.diagnostics
    }
    pub fn artifacts(&self) -> &Files {
        &self.artifacts
    }
}
/// Independent comparisons. Missing matches indicate unavailable evidence.
#[derive(Debug, Serialize)]
pub struct Reproduction {
    pub original: String,
    pub reproduction: String,
    pub original_engine: Engine,
    pub current_engine: Engine,
    pub success: bool,
    pub inputs_match: bool,
    pub configuration_match: bool,
    pub engine_match: Option<bool>,
    pub narrative_match: Option<bool>,
    pub artifacts_match: Option<bool>,
    pub trace_match: bool,
    pub diagnostics_match: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn different_engine_same_result() {
        let inputs = InputSnapshot::from_files(
            [("Series.toml".into(), include_str!("../starter.toml").into())].into(),
            false,
        )
        .unwrap();
        let mut other = Engine::current();
        other.version = "99.1.0".into();
        other.revision = None;
        other.dirty = None;
        let a = Record::capture_as(inputs, Options::default(), other).unwrap();
        let b = a.reproduce().unwrap();
        let result = a.reproduction(&b);
        assert_eq!(result.engine_match, Some(false));
        assert_eq!(result.narrative_match, Some(true));
        assert_ne!(a.manifest.id, b.manifest.id);
        let diff = compare(&a, &b);
        assert!(diff.first_divergence.is_none());
        assert!(
            diff.changes
                .iter()
                .any(|c| c.category == "engine" && c.key == "version")
        );
        assert_eq!(a.reproduction(&a).engine_match, None);
    }
}
