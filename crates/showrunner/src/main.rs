use clap::{Parser, Subcommand};
use showrunner::*;
mod archive_cli;
#[cfg(feature = "mcp")]
mod mcp;
mod room_cli;
use std::{fs, path::PathBuf, process::ExitCode};
#[derive(Parser)]
#[command(
    version,
    about,
    after_help = "Try showrunner init example, then showrunner -C example build.\nExit codes 0 success, 1 diagnostic, 2 usage, 3 requested diff status."
)]
struct Args {
    #[arg(short = 'C', long, global = true, default_value = ".")]
    project: PathBuf,
    /// Write machine-readable output to stdout
    #[arg(long, global = true)]
    json: bool,
    /// Treat enabled warnings as blocking diagnostics
    #[arg(long, global = true)]
    strict: bool,
    /// Suppress success output
    #[arg(long, global = true)]
    quiet: bool,
    /// Trace project loading to stderr
    #[arg(long, global = true)]
    verbose: bool,
    /// Include machine-readable diagnostic details with human errors
    #[arg(long, global = true)]
    explain: bool,
    #[command(subcommand)]
    cmd: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Manage development material and editorial review
    Develop {
        #[command(subcommand)]
        operation: room_cli::Develop,
    },
    /// Assemble writing context for an entity ID, review or production:ID
    Context {
        focus: String,
        #[arg(long, default_value_t = 32768)]
        limit: usize,
    },
    /// Read shared writing prompts
    Workflow {
        #[command(subcommand)]
        operation: room_cli::Workflow,
    },
    #[cfg(feature = "mcp")]
    /// Serve the selected project over stdio (explicit -C required)
    Mcp {
        #[command(subcommand)]
        operation: mcp::Mode,
    },
    /// Start a single-file production in a new directory
    Init { path: PathBuf },
    /// Check references and continuity
    #[command(visible_alias = "validate")]
    Check { path: Option<PathBuf> },
    /// Show state at a story boundary
    Replay {
        #[arg(long, conflicts_with = "before")]
        until: Option<String>,
        #[arg(long)]
        before: Option<String>,
    },
    /// Count scenes, events, appearances and author-estimated seconds
    Stats { episode: Option<String> },
    /// List scenes and events in story time
    Timeline {
        #[arg(long)]
        character: Option<String>,
    },
    /// Capture the complete project in a new immutable production directory
    Produce {
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        scenario: Option<String>,
        #[arg(long)]
        series: Option<String>,
        /// Metadata only. Capture always compiles the entire story.
        #[arg(long)]
        season: Option<u16>,
        /// Metadata only. Capture always compiles the entire story.
        #[arg(long)]
        episode: Option<String>,
        /// Snapshot Series.lock and require matching selections
        #[arg(long)]
        locked: bool,
    },
    /// Verify archive integrity without compiling
    Verify {
        record: PathBuf,
        /// Verify only the manifest and input snapshot
        #[arg(long)]
        inputs_only: bool,
    },
    /// Recompile archived inputs with the current engine into a new directory
    Reproduce {
        record: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
    },
    /// List compiler observations in sequence order
    Trace {
        record: PathBuf,
        #[arg(long)]
        scene: Option<String>,
        #[arg(long)]
        character: Option<String>,
    },
    /// Inspect historical state. Default is final, event is a trace sequence number.
    State {
        record: PathBuf,
        #[arg(long, group = "cut")]
        initial: bool,
        #[arg(long, group = "cut")]
        event: Option<usize>,
        #[arg(long, group = "cut")]
        scene: Option<String>,
        #[arg(long, requires = "scene")]
        before: bool,
        #[arg(long, group = "view")]
        character: Option<String>,
        #[arg(long, group = "view")]
        audience: bool,
    },
    /// Inspect a record directory, or inspect character ID / fact ID in a project
    Inspect {
        #[arg(value_name = "RECORD_OR_KIND")]
        kind: String,
        id: Option<String>,
        #[arg(long)]
        at: Option<String>,
    },
    /// Trace explicit downstream scene dependencies
    Impact {
        #[arg(value_parser=["scene"])]
        kind: String,
        id: String,
    },
    /// Compare two records, or compare -C project against one other project
    Diff {
        other: PathBuf,
        second: Option<PathBuf>,
        #[arg(long, requires = "second")]
        stat: bool,
        /// Return exit code 3 when the records differ
        #[arg(long, requires = "second")]
        exit_code: bool,
    },
    /// Print an SVG graph
    Graph {
        #[arg(value_parser=["relationships","dependencies"])]
        kind: String,
        #[arg(long,default_value="svg",value_parser=["svg"])]
        format: String,
    },
    /// Print an episode screenplay
    Render {
        episode: String,
        #[arg(long,default_value="fountain",value_parser=["fountain"])]
        format: String,
    },
    /// Find a bounded continuation from the final state
    Plan {
        #[arg(long, default_value_t = 1)]
        alternatives: usize,
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Check why a storylet cannot run next
    Explain { id: String },
    /// Record reviewed selections and approved file hashes locally
    Lock,
    /// Write screenplays and structured artifacts
    Build {
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Require Series.lock to match exactly
        #[arg(long)]
        locked: bool,
        /// Explicit offline mode (also the default)
        #[arg(long)]
        offline: bool,
        #[arg(long, conflicts_with = "season")]
        episode: Option<String>,
        #[arg(long)]
        season: Option<u16>,
    },
}
fn io(e: std::io::Error) -> Box<Diagnostic> {
    error("E0005", e)
}
fn run(a: &Args, status: &mut u8) -> ResultOf<String> {
    if let Some(result) = room_cli::run(a, status)? {
        return Ok(result);
    }
    if let Some(result) = archive_cli::run(a, status)? {
        return Ok(result);
    }
    let mut root = &a.project;
    match &a.cmd {
        Command::Init { path } => {
            fs::create_dir(path).map_err(io)?;
            fs::write(path.join("Series.toml"), include_str!("starter.toml")).map_err(io)?;
            return Ok("Created Series.toml".into());
        }
        Command::Check { path: Some(p) } => root = p,
        _ => {}
    }
    let mut p = load(root)?;
    if a.verbose {
        eprintln!("Loaded {} scenes", p.scenes.len())
    }
    let (episode, season) = match &a.cmd {
        Command::Build {
            episode, season, ..
        } => (episode.as_ref(), *season),
        Command::Stats { episode } => (episode.as_ref(), None),
        _ => (None, None),
    };
    if episode.is_some() || season.is_some() {
        let end = p
            .scenes
            .iter()
            .rposition(|s| {
                episode.is_some_and(|e| *e == s.episode.0) || season.is_some() && season == s.season
            })
            .ok_or_else(|| error("E0004", "Unknown selection"))?;
        if end + 1 < p.scenes.len() {
            p.outcomes.clear();
            p.scenes.truncate(end + 1)
        }
    }
    let c = compile(p)?;
    for w in &c.warnings {
        if a.strict {
            return Err(Box::new(w.clone()));
        }
        if !a.quiet && !a.json {
            eprintln!("{w}")
        }
    }
    if matches!(a.cmd, Command::Lock) {
        fs::write(root.join("Series.lock"), json(&c.selections)).map_err(io)?;
        return Ok("Recorded Series.lock".into());
    }
    if let Command::Build { locked: true, .. } = a.cmd {
        let mut locked: generation::Lock =
            serde_json::from_str(&read(root, "Series.lock")?).map_err(|e| error("E0500", e))?;
        if episode.is_some() || season.is_some() {
            locked.retain(|id, _| c.production.scenes.iter().any(|s| s.id == *id))
        }
        if json(&locked) != json(&c.selections) {
            return Err(error(
                "E0500",
                "Stale Series.lock. Review changes before running lock.",
            ));
        }
    }
    match &a.cmd {
        Command::Stats { episode } => {
            let mut p = c.production;
            if let Some(e) = episode {
                p.scenes.retain(|s| s.episode.0 == *e)
            }
            return Ok(json(&analysis::stats(&p)));
        }
        Command::Timeline { character } => {
            let id = character.clone().map(CharacterId);
            if id.as_ref().is_some_and(|i| !c.state.people.contains_key(i)) {
                return Err(error("E0001", "Unknown character"));
            }
            return Ok(json(&analysis::timeline(&c.production, id.as_ref())));
        }
        _ => {}
    }
    if let Some(output) = query(&a.cmd, &c)? {
        if a.json && matches!(a.cmd, Command::Render { .. } | Command::Graph { .. }) {
            return Ok(json(&output));
        }
        return Ok(output);
    }
    if let Command::Replay { until, before } = &a.cmd {
        let id = until.as_ref().or(before.as_ref()).cloned().map(SceneId);
        return Ok(json(&replay(
            &c.production,
            id.as_ref().map(|i| (i, until.is_some())),
        )?));
    }
    if let Command::Build { out, .. } = &a.cmd {
        let dir = out.clone().unwrap_or_else(|| root.join("dist"));
        write_artifacts(&dir, render::artifacts(&c)).map_err(io)?;
    }
    if a.json {
        return Ok(json(
            &serde_json::json!({"scenes":c.production.scenes.len(),"warnings":c.warnings}),
        ));
    }
    let count = c.production.scenes.len();
    Ok(format!(
        "OK · {count} scene{}",
        if count == 1 { "" } else { "s" }
    ))
}
fn main() -> ExitCode {
    use clap::{CommandFactory, FromArgMatches};
    let matches = Args::command().get_matches();
    let a = Args::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    #[cfg(feature = "mcp")]
    if let Command::Mcp { operation } = a.cmd {
        if matches.value_source("project") != Some(clap::parser::ValueSource::CommandLine) {
            eprintln!("Specify --project DIR");
            return ExitCode::from(2);
        }
        return mcp::serve(operation, a.project);
    }
    let mut status = 0;
    match run(&a, &mut status) {
        Ok(s) => {
            if a.quiet && status == 0 {
                return ExitCode::SUCCESS;
            }
            if s.ends_with('\n') {
                print!("{s}")
            } else if a.json {
                print!("{}", json(&serde_json::json!({"result":s})))
            } else {
                println!("{s}")
            }
            ExitCode::from(status)
        }
        Err(d) => {
            if a.json {
                print!("{}", json(&d))
            } else {
                eprintln!("{d}");
                if a.explain {
                    eprintln!("{}", json(&d))
                }
            }
            ExitCode::FAILURE
        }
    }
}

fn query(cmd: &Command, c: &Compiled) -> ResultOf<Option<String>> {
    let p = &c.production;
    let missing = || error("E0004", "Unknown query ID");
    let problem = || {
        p.planning
            .as_ref()
            .ok_or_else(|| error("E0600", "Add [planning] to Series.toml"))
    };
    let result = match cmd {
        Command::Plan {
            alternatives,
            budget,
        } => {
            let mut task = problem()?.clone();
            if let Some(b) = budget {
                task.budget = *b
            }
            json(&task.search(c, *alternatives)?)
        }
        Command::Explain { id } => {
            let task = problem()?;
            let s = task
                .storylets
                .iter()
                .find(|s| s.id.0 == *id)
                .ok_or_else(missing)?;
            let reason = task.step(&c.state, s).err();
            json(&serde_json::json!({"available":reason.is_none(),"reason":reason}))
        }
        Command::Graph { kind, .. } => render::svg(c, kind == "relationships"),
        Command::Render { episode, .. } => {
            let s = p
                .scenes
                .iter()
                .find(|s| s.episode.0 == *episode)
                .ok_or_else(missing)?;
            render::fountain(p, &s.episode)
        }
        Command::Impact { id, .. } => {
            let s = p
                .scenes
                .iter()
                .find(|s| s.id.0 == *id)
                .ok_or_else(missing)?;
            json(&analysis::impact(p, &s.id))
        }
        Command::Diff { other, .. } => json(&analysis::diff(c, &compile(load(other)?)?)),
        Command::Inspect {
            kind,
            id: Some(id),
            at,
        } => {
            if !matches!(kind.as_str(), "character" | "fact") {
                return Err(error("E0005", "Choose character or fact"));
            }
            let boundary = at
                .as_ref()
                .map(|id| {
                    p.scenes
                        .iter()
                        .rev()
                        .find(|s| s.id.0 == *id || s.episode.0 == *id)
                        .ok_or_else(missing)
                })
                .transpose()?;
            let state = replay(p, boundary.map(|s| (&s.id, true)))?;
            if kind == "character" {
                json(
                    state
                        .people
                        .get(&CharacterId(id.clone()))
                        .ok_or_else(missing)?,
                )
            } else {
                let f = FactId(id.clone());
                let value = state.facts.get(&f).ok_or_else(missing)?;
                let history: Vec<_> = p
                    .scenes
                    .iter()
                    .filter(|s| boundary.is_none_or(|b| s.at <= b.at))
                    .flat_map(|s| {
                        s.events
                            .iter()
                            .filter(|e| e.action.fact() == Some(&f))
                            .map(|e| (&s.episode, &s.id, e))
                    })
                    .collect();
                json(
                    &serde_json::json!({"truth":value,"audience":state.audience.contains(&f),"events":history}),
                )
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

/// Stage the complete set before replacing any file. Publish the manifest last.
fn write_artifacts(
    dir: &std::path::Path,
    files: std::collections::BTreeMap<String, String>,
) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let manifest = dir.join("manifest.json");
    let previous = match fs::read(&manifest) {
        Ok(data) => serde_json::from_slice(&data)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::Value::Null,
        Err(e) => return Err(e),
    };
    for name in files.keys() {
        let path = dir.join(name);
        if path.is_symlink()
            || path.try_exists()?
                && (!path.is_file()
                    || name != "manifest.json" && !previous["blake3"][name].is_string())
        {
            return Err(std::io::Error::other(format!(
                "Refusing to replace unrelated {name}. Choose a clean output directory."
            )));
        }
    }
    let staging = dir.join(format!(".showrunner-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let result = (|| {
        for (file, data) in &files {
            fs::write(staging.join(file), data)?
        }
        for file in files.keys().filter(|f| *f != "manifest.json") {
            fs::rename(staging.join(file), dir.join(file))?
        }
        fs::rename(staging.join("manifest.json"), manifest)
    })();
    let cleanup = fs::remove_dir_all(staging);
    result.and(cleanup)
}
