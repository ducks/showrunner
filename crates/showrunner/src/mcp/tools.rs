use super::*;
use schemars::JsonSchema;
use serde::Deserialize;
use showrunner::{
    ResultOf, error,
    record::{Boundary, compare},
    room::{Entity, Filter},
};

macro_rules! params{
 ($($name:ident{$($key:ident:$ty:ty),*})*)=>{$(
 #[derive(Deserialize,JsonSchema)]
 #[serde(deny_unknown_fields)]
 struct $name{$($key:$ty),*}
 )*}
}
params! {
 Empty{}
 Id{id:String}
 Focus{focus:String,limit:Option<usize>}
 Put{entity:Entity,revision:Option<String>}
 Draft{id:String,text:String,revision:String}
 Change{id:String,revision:String}
 Order{id:String,order:i32,revision:String}
 Pair{left:String,right:String}
 Cut{id:String,scene:Option<String>,event:Option<usize>,initial:Option<bool>}
 Page{id:String,offset:Option<usize>,limit:Option<usize>}
}
pub struct Entry {
    pub spec: Tool,
    pub invoke: Handler,
}
type Handler = Box<dyn Fn(&Room, Value) -> ResultOf<Value> + Send + Sync>;
fn entry<T: JsonSchema + serde::de::DeserializeOwned + 'static>(
    name: &'static str,
    description: &'static str,
    write: bool,
    run: impl Fn(&Room, T) -> ResultOf<Value> + Send + Sync + 'static,
) -> Entry {
    Entry {
        spec: Tool::new(name, description, JsonObject::new())
            .with_input_schema::<T>()
            .with_annotations(
                ToolAnnotations::new()
                    .read_only(!write)
                    .destructive(write)
                    .open_world(false)
                    .idempotent(!write),
            ),
        invoke: Box::new(move |r, v| {
            run(r, serde_json::from_value(v).map_err(|e| error("E0800", e))?)
        }),
    }
}
fn saved(room: Room) -> ResultOf<Value> {
    Ok(json!({"revision":room.revision()}))
}
pub fn catalog(read_only: bool) -> Vec<Entry> {
    let mut tools = vec![
        entry(
            "project_status",
            "Get room counts, revision, missing drafts, reference issues and formal diagnostics.",
            false,
            |r, _: Empty| Ok(r.status()),
        ),
        entry(
            "project_context",
            "Assemble author context for an entity ID, review or production:ID. Limit is section bytes. Check omissions.",
            false,
            |r, q: Focus| Ok(json!(r.context(&q.focus, q.limit.unwrap_or(32768))?)),
        ),
        entry(
            "entity_search",
            "List or filter development entities, notes, proposals and unused items. Text includes profiles and scripts.",
            false,
            |r, q: Filter| Ok(json!({"entities":r.search(&q),"revision":r.revision()})),
        ),
        entry(
            "entity_get",
            "Read one development entity, its Markdown and current revision.",
            false,
            |r, q: Id| r.document(&q.id),
        ),
        entry(
            "episode_outline",
            "Review ordered plots, beats and planned scenes for an episode.",
            false,
            |r, q: Id| Ok(json!({"outline":r.outline(&q.id)?})),
        ),
        entry(
            "screenplay_get",
            "Read a scene's exact Fountain draft and revision.",
            false,
            |r, q: Id| Ok(json!({"text":r.screenplay(&q.id)?,"revision":r.revision()})),
        ),
        entry(
            "proposal_preview",
            "Review the current before and after values and approval revision.",
            false,
            |r, q: Id| r.preview(&q.id),
        ),
        entry(
            "continuity_check",
            "Compile the live project in memory and return formal diagnostics only.",
            false,
            |r, _: Empty| {
                let rec = r.capture()?;
                Ok(json!({"success":rec.manifest().success,"diagnostics":rec.diagnostics()}))
            },
        ),
        entry(
            "production_list",
            "List local production directory IDs.",
            false,
            |r, _: Empty| Ok(json!({"ids":r.productions()?})),
        ),
        entry(
            "production_verify",
            "Verify an archive offline and inspect its manifest and diagnostics.",
            false,
            |r, q: Id| {
                let rec = r.open(&q.id)?;
                Ok(json!({"manifest":rec.manifest(),"diagnostics":rec.diagnostics()}))
            },
        ),
        entry(
            "production_diff",
            "Compare verified records by directory ID and locate divergence.",
            false,
            |r, q: Pair| Ok(json!(compare(&r.open(&q.left)?, &r.open(&q.right)?))),
        ),
        entry(
            "narrative_state",
            "Read verified final state or one cut. Scene is before entry, event is after a 1-based compiler observation.",
            false,
            |r, q: Cut| {
                let cut = match (q.initial.unwrap_or(false), q.scene.as_deref(), q.event) {
                    (true, None, None) => Boundary::Initial,
                    (false, None, None) => Boundary::Final,
                    (false, Some(s), None) => Boundary::Before(s),
                    (false, None, Some(i)) => Boundary::Sequence(i),
                    _ => return Err(error("E0800", "Choose only one boundary")),
                };
                Ok(json!(r.open(&q.id)?.state(cut)?))
            },
        ),
        entry(
            "narrative_trace",
            "Read a verified trace page by zero-based offset, at most 100 rows.",
            false,
            |r, q: Page| r.trace_page(&q.id, q.offset.unwrap_or(0), q.limit.unwrap_or(50)),
        ),
    ];
    if !read_only {
        tools.extend([
 entry("entity_put","Create a development entity including a note or proposal. For complete replacement supply current room revision. Rewrites TOML formatting.",true,|r,q:Put|saved(r.put(&toml::to_string_pretty(&q.entity).map_err(|e|error("E0800",e))?,q.revision.as_deref())?)),
 entry("beat_reorder","Set development sort order without changing IDs or fictional time.",true,|r,q:Order|saved(r.reorder(&q.id,q.order,&q.revision)?)),
 entry("screenplay_put","Save exact Fountain for a planned scene. Get writer authorization before replacing existing work.",true,|r,q:Draft|saved(r.draft(&q.id,&q.text,&q.revision)?)),
 entry("proposal_apply","Only after explicit writer approval of proposal_preview, apply one creative field and mark accepted.",true,|r,q:Change|saved(r.apply(&q.id,&q.revision)?)),
 entry("production_capture","Capture the live formal sources in a new productions/ID. Check success for failed attempts.",true,|r,q:Id|{let rec=r.capture()?;r.persist(&q.id,&rec)?;Ok(json!(rec.manifest()))}),
 entry("production_reproduce","Verify left, recompile archived inputs and persist a new right ID.",true,|r,q:Pair|{let rec=r.open(&q.left)?;let new=rec.reproduce()?;r.persist(&q.right,&new)?;Ok(json!(rec.reproduction(&new)))})
 ])
    }
    tools
}
