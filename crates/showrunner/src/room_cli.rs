use super::*;
use room::{Filter, Room, workflows};
use serde_json::json as data;

#[derive(Subcommand)]
pub enum Workflow {
    List,
    Show { name: String },
}
#[derive(Subcommand)]
pub enum Develop {
    /// Start a series specification without requiring a compiler project
    Init,
    /// Counts, issues, unwritten drafts and compiler diagnostics
    Status,
    /// Check references and dependency cycles
    Validate,
    /// Search structured documents, Markdown profiles and Fountain
    #[command(visible_alias = "search")]
    List(Filter),
    Show {
        id: String,
    },
    /// Create from TOML or replace with --revision
    Put {
        file: PathBuf,
        #[arg(long)]
        revision: Option<String>,
    },
    /// Show directed relationships, optionally involving one character
    Matrix {
        character: Option<String>,
    },
    /// Print an ordered plot, beat and scene sheet
    Outline {
        episode: String,
    },
    /// Change a beat's development sort key
    Reorder {
        id: String,
        order: i32,
        #[arg(long)]
        revision: String,
    },
    /// Copy an item into a proposed details field
    Promote {
        item: String,
        proposal: String,
        target: String,
        field: String,
    },
    Preview {
        id: String,
    },
    /// Accept a proposal using the revision from preview
    Apply {
        id: String,
        #[arg(long)]
        revision: String,
    },
    /// Write a reviewed scene draft from a local Fountain file
    Draft {
        id: String,
        file: PathBuf,
        #[arg(long)]
        revision: String,
    },
    Screenplay {
        id: String,
    },
    /// Print a candidate Series.toml scene table
    Fragment {
        id: String,
        #[arg(long)]
        at: u64,
    },
}
pub fn run(a: &Args, status: &mut u8) -> ResultOf<Option<String>> {
    let show = |text: &str| {
        if a.json {
            json(&data!({"text":text}))
        } else {
            text.into()
        }
    };
    let output = match &a.cmd {
        Command::Workflow { operation } => match operation {
            Workflow::List => {
                if a.json {
                    json(
                        &workflows::WORKFLOWS
                            .iter()
                            .map(|w| (w.0, w.1))
                            .collect::<std::collections::BTreeMap<_, _>>(),
                    )
                } else {
                    workflows::WORKFLOWS
                        .iter()
                        .map(|w| format!("{}  {}\n", w.0, w.1))
                        .collect()
                }
            }
            Workflow::Show { name } => {
                show(workflows::find(name).ok_or_else(|| error("E0800", "Unknown workflow"))?)
            }
        },
        Command::Context { focus, limit } => {
            let b = Room::load(&a.project)?.context(focus, *limit)?;
            if a.json { json(&b) } else { b.markdown() }
        }
        Command::Develop { operation } => {
            let r = if matches!(operation, Develop::Init) {
                Room::init(&a.project)?
            } else {
                Room::load(&a.project)?
            };
            let saved = |room: Room| json(&data!({"revision":room.revision()}));
            match operation {
                Develop::Init | Develop::Status => json(&r.status()),
                Develop::Validate => {
                    let issues = r.validate();
                    if !issues.is_empty() {
                        *status = 1
                    }
                    json(&data!({"issues":issues}))
                }
                Develop::List(q) => json(&r.search(q)),
                Develop::Show { id } => json(&r.document(id)?),
                Develop::Put { file, revision } => {
                    saved(r.put(&fs::read_to_string(file).map_err(io)?, revision.as_deref())?)
                }
                Develop::Matrix { character } => json(&r.matrix(character.as_deref())),
                Develop::Outline { episode } => {
                    let sheet = r.outline(episode)?;
                    if a.json {
                        json(&sheet)
                    } else {
                        sheet
                            .iter()
                            .map(|e| {
                                format!(
                                    "- {:?} · {} · {}\n",
                                    e.kind,
                                    e.id,
                                    e.title.as_deref().unwrap_or("")
                                )
                            })
                            .collect()
                    }
                }
                Develop::Reorder {
                    id,
                    order,
                    revision,
                } => saved(r.reorder(id, *order, revision)?),
                Develop::Promote {
                    item,
                    proposal,
                    target,
                    field,
                } => saved(r.promote(item, proposal, target, field)?),
                Develop::Preview { id } => json(&r.preview(id)?),
                Develop::Apply { id, revision } => saved(r.apply(id, revision)?),
                Develop::Draft { id, file, revision } => {
                    saved(r.draft(id, &fs::read_to_string(file).map_err(io)?, revision)?)
                }
                Develop::Screenplay { id } => show(r.screenplay(id)?),
                Develop::Fragment { id, at } => show(&r.fragment(id, *at)?),
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(output))
}
