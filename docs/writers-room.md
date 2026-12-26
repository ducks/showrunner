# From premise to production

A series specification may describe a feature, a teaser or a season that repeats the same starting conditions. Write what you know. A draft can have missing references and no plot yet. You can develop the entire project in an editor with no agent or model.

## First scene

Use an installed showrunner or put the repository's target/debug directory on PATH after make build. Start in a fresh directory.

```sh
showrunner -C crossing develop init
cd crossing
cat >development/spec.toml <<'TOML'
kind = "series"
id = "spec"
title = "Last Boat"
constraints = ["Only natural sound"]
[details]
premise = "A ferryman waits for his replacement."
tone = "Observant and spare"
TOML
cat >development/lee.toml <<'TOML'
kind = "character"
id = "lee"
title = "Lee"
[details]
wants = "One night off"
needs = "To ask for help"
voice = "Speaks in distances"
TOML
printf 'A strong swimmer who hates getting wet.\n' >development/lee.md
printf 'kind="location"\nid="pier"\n' >development/pier.toml
printf 'kind="episode"\nid="short"\nnumber=0\n' >development/short.toml
cat >development/wait.toml <<'TOML'
kind = "scene"
id = "wait"
location = "pier"
characters = ["lee"]
episode = "short"
seconds = 20
[details]
purpose = "Lee decides whether to untie the boat."
TOML
cat >development/rope.toml <<'TOML'
kind = "beat"
id = "rope"
order = 10
episode = "short"
scene = "wait"
title = "Lee ties another knot."
TOML
showrunner develop status
showrunner develop outline short
showrunner context wait
cat >development/wait.fountain <<'FOUNTAIN'
EXT. PIER - DUSK

Lee looks up the empty road. Ties another knot.
FOUNTAIN
showrunner develop validate
```

The scene context reports unavailable state until the formal project exists. Give the compiler its initial conditions. Review the fragment first and append it once. Only do this in the new example project.

```sh
cat >Series.toml <<'TOML'
schema = 1
title = "Last Boat"
locations = ["pier"]
characters = [{ id="lee", name="Lee", location="pier" }]
TOML
showrunner develop fragment wait --at 10
showrunner develop fragment wait --at 10 >>Series.toml
showrunner check
showrunner context wait
showrunner build
showrunner produce -o productions/first
showrunner verify productions/first
showrunner context production:first
```

A fragment suggests cast, episode (or the scene ID), location, duration, occurrence tick and source. Review those staging decisions in Series.toml. Edit formal evidence, events, scene chronology and presentation there. Development order never schedules events. No command imports claims from prose. A proposal can change the author's plan without changing the current production. Records archive only the formal inputs actually consumed, including referenced Fountain. Preserve the development tree in Git to retain the rest of the writing history.

## Files and fields

A development directory is optional. Store one UTF-8 document per development/ID.toml, an optional ID.md profile and an optional ID.fountain for a scene. Documents share one namespace. Use 1–96 ASCII letters, digits, hyphens or underscores. Avoid device names, case collisions and the reserved review focus. Use the same IDs in the compiler for matching scenes and actors. Other project files are outside the room. Keep notes and profiles out of formal source paths unless you intend to publish their contents.

Each document needs kind and id. Optional title, category, author, tags, constraints, seconds, number and order provide metadata. Use string pairs in [details] for creative fields and longer Markdown alongside the file. Unknown top-level keys are errors. Omit unknown information. Explicit references use season, episode, plot, scene, location, characters (list), links (any IDs), depends_on and setups (lists of same-kind prerequisites). Validation checks missing references, mismatched types, beat membership and dependency cycles. Reordering never rewrites a dependency. An editor can save incomplete graphs. The API rejects newly introduced issues.

| Kind | Suggested details and use |
|---|---|
| series | working_title, logline, synopsis, format, audience, story_engine, themes, tone, visual_direction, perspectives, rules |
| character | pronouns, aliases, occupation, history, wants, fears, contradictions, boundaries, pressure, voice, humor, public, private |
| relationship | source and target are required character IDs. Write independent reverse rows. Use history, power, private and conflicting_objectives in details. Status reports explicit conflicts only |
| world, location, organization, object | Describe rules, props, cultural conventions, technology or history. Link related IDs |
| season | initial_conditions, trajectories, scenario, responsibilities and experimental rules. Episodes may be independent |
| episode | premise, question, stakes, alternatives. Season and number are optional. Zero is valid |
| plot, beat, scene | Use order for development, details.act or details.sequence for grouping. Link a payoff with setups. List purpose, objective, obstacle and opening and closing circumstances |
| item | Category can be a joke, premise, dialogue, research, alternate ending or other material. Store the proposed wording in details.text |
| note | Use category, target, author and details.observation, concern and suggestion |
| proposal | Target a creative entity. Supply change.field and change.value, plus rationale in details. Link prior proposals or notes with links |

## Everyday commands

Use --json for scripts. Most structured queries also display JSON in a terminal. Outline and context default to Markdown. Lists sort by ID. Outlines group plots, beats and scenes by order then ID. The matrix is sparse and directional.

```sh
showrunner develop list --kind character
showrunner develop show lee
showrunner develop matrix lee
showrunner develop search --kind item --text knot --tag harbor
showrunner develop list --kind note --target wait
showrunner develop list --kind proposal --status proposed
showrunner develop list --character lee --location pier
showrunner develop list --season one --episode short
showrunner develop screenplay wait
showrunner workflow list
```

Filters combine with AND and match explicit fields. Text searches raw TOML, Markdown and Fountain case-insensitively. Status counts the development files and reports drafts without matching nonempty Fountain. Compiler-only scenes are outside this measure. Null continuity means there is no formal source. Use check for a blocking formal result and develop validate for a blocking reference check. Neither evaluates creative quality.

## Review and collaboration

Use a distinct ID for each reviewer’s note. A note starts with explicit status open and can move to discussion, accepted, resolved, rejected or deferred. These judgments have no compiler effect. Creative documents default to draft and also support planned, written, established, deferred and unused. A proposal may be draft, proposed, deferred, rejected, superseded or accepted. Rejected, superseded and accepted proposals are closed to API replacement. Create a new linked proposal for another attempt.

```toml
kind = "proposal"
id = "shorter"
status = "proposed"
author = "River"
target = "lee"
change = { field = "voice", value = "Gives distances to the nearest mile" }
[details]
rationale = "Make the precision playable."
```

Save this as a separate candidate file outside development. Run develop put FILE to create, or develop put FILE --revision DIGEST to replace a whole document. Run develop preview shorter, review the exact change with the writer, then develop apply shorter --revision DIGEST using the returned revision only after approval. This updates one target details field and marks the proposal accepted. Rejection through put leaves its target unchanged. Use develop promote ITEM NEW_ID TARGET FIELD to copy details.text into a separate proposal. Preserve unused alternatives in item files.

For drafts use develop draft SCENE FILE --revision DIGEST. For order use develop reorder BEAT INTEGER --revision DIGEST. The revision from status, show or preview covers the BLAKE3 hash of the pretty JSON map of all recognized development filenames and exact text. An unrelated edit can require another review. Cooperating writers serialize on development/.room-lock, recheck the revision and replace files by rename. Ignore .room-lock and .pending-* in Git. Editors can bypass these controls. Use a trusted local filesystem without hostile concurrent filesystem changes. Approval writes two files with rollback on ordinary failure. A crash between renames needs manual reconciliation. Keep backups and review diffs.

## Context and embedding

Use context ID for an entity, context review for all material or context production:ID for archived observations. Select the series specification, focus, direct children, linked prerequisites, relevant directed rows and related items, notes and proposals. Reference closure follows explicit links. A profile can contain future plans. Keep them in author context. Only the separately labeled scene entry state comes from the formal recorder. It combines story order for characters and world truth with presentation order for audience knowledge. Missing boundaries receive an unavailable marker. No later state is substituted.

Constraints have first priority, followed by available formal observations and the focused material. Remaining documents sort by kind, optional order and ID. --limit defaults to 32768 bytes of compact JSON section data. Whole sections that do not fit appear by source in omitted. The envelope, Markdown formatting and omission list are additional bytes. Always inspect omissions before drafting. This is an author tool, with no per-character access controls.

```rust
use showrunner::{ResultOf, room::Room};
use std::path::Path;

fn review(root: &Path) -> ResultOf<String> {
    let room = Room::load(root)?;
    let bundle = room.context("review", 16_384)?;
    Ok(bundle.markdown())
}
```

Room holds an in-memory development snapshot. Each mutation returns a fresh Room. Capture reads live compiler inputs when requested. Use record::Record to freeze an execution. See docs/productions.md for archival inspection and docs/mcp.md for agent access.
