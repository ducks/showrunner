//! CLI adapter for records. Archive paths are relative to the invoking directory.
use super::*;
use record::{Boundary, Record, Step};
use serde_json::json;
use std::fmt::Write;
use std::path::Path;

fn manifest_with_diagnostics(r: &Record) -> serde_json::Value {
    let mut doc = json!(r.manifest());
    doc["diagnostics"] = json!(r.diagnostics());
    doc
}
fn details(r: &Record) -> String {
    let m = r.manifest();
    let mut out = format!(
        "{}  {}\n{} {}  revision {}  dirty {}\nInputs  {}\nExecution  {}\nNarrative  {}\nArtifacts  {}   Errors  {}   Warnings  {}",
        if m.success {
            "Production"
        } else {
            "Failed attempt"
        },
        m.id,
        m.engine.name,
        m.engine.version,
        m.engine.revision.as_deref().unwrap_or("unknown"),
        m.engine
            .dirty
            .map_or_else(|| "unknown".to_string(), |b| b.to_string()),
        m.input_digest,
        json!(m.execution),
        m.narrative_digest.as_deref().unwrap_or("unavailable"),
        m.artifacts.len(),
        m.errors,
        m.warnings
    );
    for (key, v) in json!(m.metadata).as_object().unwrap() {
        if !v.is_null() {
            let _ = write!(out, "\n{key}  {v}");
        }
    }
    for (file, digest) in &m.inputs {
        let _ = write!(out, "\n  {file}  {digest}");
    }
    for d in r.diagnostics() {
        let _ = write!(
            out,
            "\n{}[{}] {}:{}  {}",
            d["severity"].as_str().unwrap_or_default(),
            d["code"].as_str().unwrap_or_default(),
            d["file"].as_str().unwrap_or_default(),
            d["line"],
            d["message"].as_str().unwrap_or_default()
        );
    }
    out
}
fn matches_character(t: &record::TraceEvent, id: &str) -> bool {
    t.character().is_some_and(|who| who.0 == id)
        || match &t.step {
            Step::Entered | Step::Completed => t
                .source
                .as_ref()
                .is_some_and(|s| s.cast.iter().any(|w| w.0 == id)),
            Step::Event { event, .. } => match &event.action {
                Action::Transfer { to, .. } | Action::Trust { target: to, .. } => to.0 == id,
                _ => false,
            },
            _ => false,
        }
}
pub(super) fn run(a: &Args, status: &mut u8) -> ResultOf<Option<String>> {
    let result = match &a.cmd {
        Command::Produce {
            output,
            name,
            scenario,
            series,
            episode,
            season,
            locked,
        } => {
            let metadata = record::Metadata {
                name: name.clone(),
                scenario: scenario.clone(),
                series: series.clone(),
                episode: episode.clone(),
                season: *season,
            };
            let r = Record::from_project(
                &a.project,
                *locked,
                record::Options {
                    metadata,
                    strict: a.strict,
                },
            )?;
            r.write_to(output)?;
            if !r.manifest().success {
                *status = 1
            }
            if a.json {
                json(&manifest_with_diagnostics(&r))
            } else {
                format!("Saved {}\n{}", output.display(), details(&r))
            }
        }
        Command::Verify {
            record: path,
            inputs_only: true,
        } => {
            let snapshot = record::InputSnapshot::from_archive(path)?;
            if a.json {
                json(&json!({"scope":"inputs","verified":true,"input_digest":snapshot.digest()}))
            } else {
                format!("Inputs verified  {}", snapshot.digest())
            }
        }
        Command::Verify { record: path, .. } => {
            let m = record::verify(path)?;
            if a.json {
                json(&json!({"verified":true,"id":m.id,"success":m.success}))
            } else {
                format!(
                    "Integrity verified  {} ({})",
                    m.id,
                    if m.success {
                        "success"
                    } else {
                        "failed attempt"
                    }
                )
            }
        }
        Command::Inspect { kind, id: None, at } => {
            if at.is_some() {
                return Err(error("E0704", "Use state --scene for an archived scene"));
            }
            let r = Record::open(Path::new(kind))?;
            if a.json {
                json(&manifest_with_diagnostics(&r))
            } else {
                details(&r)
            }
        }
        Command::Reproduce {
            record: path,
            output,
        } => {
            let original = Record::open(path)?;
            let fresh = original.reproduce()?;
            fresh.write_to(output)?;
            let report = original.reproduction(&fresh);
            if !report.success {
                *status = 1
            }
            if a.json {
                json(&report)
            } else {
                let label = |v| match v {
                    Some(true) => "match",
                    Some(false) => "different",
                    None => "unavailable",
                };
                format!(
                    "Integrity verified. Archived engine {} at {}. Recompiled with installed Showrunner {}\nSaved {}\nEngine provenance  {}\nNarrative  {}\nArtifacts  {}\nTrace  {}\nDiagnostics  {}\n{}",
                    report.original_engine.version,
                    report
                        .original_engine
                        .revision
                        .as_deref()
                        .unwrap_or("unknown"),
                    report.current_engine.version,
                    output.display(),
                    label(report.engine_match),
                    label(report.narrative_match),
                    label(report.artifacts_match),
                    label(Some(report.trace_match)),
                    label(Some(report.diagnostics_match)),
                    details(&fresh)
                )
            }
        }
        Command::Trace {
            record: path,
            scene,
            character,
        } => {
            let r = Record::open(path)?;
            let rows: Vec<_> = r
                .trace()
                .iter()
                .filter(|t| {
                    scene
                        .as_ref()
                        .is_none_or(|s| t.source.as_ref().is_some_and(|o| o.scene.0 == *s))
                        && character.as_ref().is_none_or(|w| matches_character(t, w))
                })
                .collect();
            if a.json {
                json(&rows)
            } else {
                let mut out = String::new();
                for row in rows {
                    let source = row
                        .source
                        .as_ref()
                        .map(|s| format!("{} / {} ({}:{})", s.episode, s.scene, s.file, s.line))
                        .unwrap_or_default();
                    let _ = writeln!(
                        out,
                        "{:4} {:?} {} {}",
                        row.sequence,
                        row.phase,
                        source,
                        json!(row.step)
                    );
                    if a.verbose {
                        for change in &row.changes {
                            let _ = writeln!(
                                out,
                                "     {}  {} → {}",
                                change.path.join("/"),
                                json!(change.before),
                                json!(change.after)
                            );
                        }
                    }
                }
                out
            }
        }
        Command::State {
            record: path,
            initial,
            event,
            scene,
            before,
            character,
            audience,
        } => {
            let r = Record::open(path)?;
            let cut = if *initial {
                Boundary::Initial
            } else if let Some(n) = event {
                Boundary::Sequence(*n)
            } else if let Some(id) = scene {
                if *before {
                    Boundary::Before(id)
                } else {
                    Boundary::After(id)
                }
            } else {
                Boundary::Final
            };
            let state = r.state(cut)?;
            if let Some(id) = character {
                json(
                    state
                        .people
                        .get(&CharacterId(id.clone()))
                        .ok_or_else(|| error("E0001", format!("Unknown character {id}")))?,
                )
            } else if *audience {
                json(&state.audience)
            } else {
                json(&state)
            }
        }
        Command::Diff {
            other,
            second: Some(right),
            stat,
            exit_code,
        } => {
            let diff = record::compare(&Record::open(other)?, &Record::open(right)?);
            if *exit_code && diff.different() {
                *status = 3
            }
            if a.json {
                json(&diff)
            } else {
                diff.summary(*stat)
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}
