//! Observation only. The live reducer supplies every decision and resulting state.
use super::*;

/// A replacement at an object path. None removes the key. Arrays are atomic.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub path: Vec<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub before: Option<Value>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub after: Option<Value>,
}
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}
pub(super) fn changes(a: &Value, b: &Value) -> Vec<Change> {
    fn visit(path: &mut Vec<String>, a: Option<&Value>, b: Option<&Value>, out: &mut Vec<Change>) {
        if a == b {
            return;
        }
        if let (Some(Value::Object(x)), Some(Value::Object(y))) = (a, b) {
            for k in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                path.push(k.clone());
                visit(path, x.get(k), y.get(k), out);
                path.pop();
            }
        } else {
            out.push(Change {
                path: path.clone(),
                before: a.cloned(),
                after: b.cloned(),
            })
        }
    }
    let mut out = vec![];
    visit(&mut vec![], Some(a), Some(b), &mut out);
    out
}
/// Recorded compiler passes, ordered independently of scene ticks.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Compilation,
    Story,
    Presentation,
}
/// Trace payloads describe explicit annotations. An unsuccessful action has no effects.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    Started,
    Initialized,
    Entered,
    Completed,
    Check {
        condition: Condition,
        stage: String,
        passed: bool,
    },
    Event {
        event: Event,
        applied: bool,
    },
    Reveal {
        event: EventId,
        fact: FactId,
    },
    Diagnostic {
        index: usize,
    },
    Succeeded,
    Failed,
}
/// Stable provenance for one scene in both orders.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub scene: SceneId,
    pub episode: EpisodeId,
    pub at: u64,
    pub presentation: usize,
    pub line: usize,
    pub file: String,
    pub cast: Vec<CharacterId>,
}
/// One JSON Lines row. Sequence numbers start at one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceEvent {
    pub sequence: usize,
    pub phase: Phase,
    pub source: Option<Origin>,
    pub step: Step,
    pub changes: Vec<Change>,
}
impl TraceEvent {
    /// The actor for an action or condition, when specified.
    pub fn character(&self) -> Option<&CharacterId> {
        match &self.step {
            Step::Event { event, .. } => event.action.actor(),
            Step::Check {
                condition: Condition::Knows { who, .. } | Condition::At { who, .. },
                ..
            } => Some(who),
            _ => None,
        }
    }
}
#[derive(Default)]
pub(crate) struct Recorder {
    pub initial: Option<State>,
    pub events: Vec<TraceEvent>,
    previous: Value,
}
impl Recorder {
    pub fn start_state(&mut self, state: &State) {
        self.initial = Some(state.clone());
        self.previous = serde_json::json!(state);
        self.push(Phase::Compilation, None, Step::Initialized, None)
    }
    pub fn push(
        &mut self,
        phase: Phase,
        scene: Option<(&Scene, usize)>,
        step: Step,
        state: Option<&State>,
    ) {
        let source = scene.map(|(s, i)| Origin {
            scene: s.id.clone(),
            episode: s.episode.clone(),
            at: s.at,
            presentation: i + 1,
            line: s.line,
            file: "Series.toml".into(),
            cast: s.cast.clone(),
        });
        let mut delta = vec![];
        if let Some(state) = state {
            let mut next = serde_json::json!(state);
            // Story replay validates reveals; the audience projection commits them later.
            if phase == Phase::Story {
                next["audience"] = serde_json::json!([])
            }
            delta = changes(&self.previous, &next);
            self.previous = next;
        }
        self.events.push(TraceEvent {
            sequence: self.events.len() + 1,
            phase,
            source,
            step,
            changes: delta,
        })
    }
}
/// A scene combines a story cut with the matching presentation cut.
#[derive(Clone, Copy, Debug)]
pub enum Boundary<'a> {
    Initial,
    Final,
    Sequence(usize),
    Before(&'a str),
    After(&'a str),
}
fn patch(state: &mut Value, delta: &Change) -> ResultOf<()> {
    let Some((key, parents)) = delta.path.split_last() else {
        return Err(invalid("Empty state path"));
    };
    let mut value = state;
    for parent in parents {
        value = value
            .get_mut(parent)
            .ok_or_else(|| invalid("Missing state path"))?
    }
    let map = value
        .as_object_mut()
        .ok_or_else(|| invalid("Invalid state path"))?;
    if map.get(key) != delta.before.as_ref() {
        return Err(invalid("Trace pre-state mismatch"));
    }
    if let Some(after) = &delta.after {
        map.insert(key.clone(), after.clone());
    } else {
        map.remove(key);
    }
    Ok(())
}
impl Record {
    /// Read a historical state using recorded deltas, without rerunning the engine.
    pub fn state(&self, cut: Boundary<'_>) -> ResultOf<State> {
        let unsupported = || error("E0704", "State unavailable at this boundary");
        let mut state = serde_json::json!(self.initial.as_ref().ok_or_else(unsupported)?);
        let stop = match cut {
            Boundary::Initial => return self.initial.clone().ok_or_else(unsupported),
            Boundary::Final if !self.manifest.success => return Err(unsupported()),
            Boundary::Sequence(n) => {
                if n > self.trace.len()
                    || !self.trace[..n]
                        .iter()
                        .any(|t| matches!(t.step, Step::Initialized))
                {
                    return Err(unsupported());
                }
                [n, n]
            }
            Boundary::Before(id) | Boundary::After(id) => {
                let find = |phase| {
                    self.trace
                        .iter()
                        .find(|t| {
                            t.phase == phase
                                && t.source.as_ref().is_some_and(|s| s.scene.0 == id)
                                && matches!(
                                    (cut, &t.step),
                                    (Boundary::Before(_), Step::Entered)
                                        | (Boundary::After(_), Step::Completed)
                                )
                        })
                        .map(|t| t.sequence)
                        .ok_or_else(unsupported)
                };
                [find(Phase::Story)?, find(Phase::Presentation)?]
            }
            Boundary::Final => [self.trace.len(); 2],
        };
        for row in &self.trace {
            if row.sequence <= stop[usize::from(row.phase == Phase::Presentation)] {
                for change in &row.changes {
                    patch(&mut state, change)?
                }
            }
        }
        serde_json::from_value(state).map_err(invalid)
    }
}
