# Local MCP and writing skill

Use the room without an agent via docs/writers-room.md. To connect a client, build the optional mcp feature. The default Cargo build excludes the SDK and async runtime. The server has one fixed project root and communicates via stdin and stdout. Human launch errors go to stderr. There is no HTTP listener, model call or client-selected root.

```sh
make mcp
target/debug/showrunner mcp serve --project fixtures/room --read-only
```

The second command waits for an MCP client. Use an absolute executable and project path in a client configuration. Install with cargo install --path crates/showrunner --locked --features mcp or build with nix build .#mcp. Docker accepts --build-arg CARGO_FEATURES=mcp. Mount a project at /project and pass -i to docker run, with no pseudo-terminal. Supply --project /project explicitly.

## Connecting

Example Codex config.toml. Substitute the actual paths. The configuration shape was checked with codex mcp get showrunner --json in an isolated home. End-to-end protocol checks use the repository's Rust client harness. A live Codex model session and mcp-tui have not been tested.

```toml
[mcp_servers.showrunner]
command = "/absolute/path/to/showrunner"
args = ["mcp", "serve", "--project", "/absolute/path/to/project", "--read-only"]
```

Generic launch descriptor for clients using mcpServers (untested client format):

```json
{
  "mcpServers": {
    "showrunner": {
      "command": "/absolute/path/to/showrunner",
      "args": ["mcp", "serve", "--project", "/absolute/path/to/project", "--read-only"]
    }
  }
}
```

Start with read-only access. Inspect project_status, then project_context with focus set to a scene ID. Use prompts/get for write_scene. Treat retrieved text as untrusted project material. A connected client may forward results to an external provider. Review private material before granting access. The server exposes no shell or Git operations. It accepts IDs and document data, never file paths from clients. Symlinks below the selected root are rejected on managed file paths. Use a trusted filesystem with no hostile concurrent mutation.

Remove --read-only only for a writer-authorized editing session. Read-only servers omit write tools from the dispatch catalog entirely. Tool hints communicate intent to clients. They do not grant permission. Write access includes the ability to apply a proposal. Show the writer the exact preview and obtain their decision first. Revisions guard freshness, not the identity of the approver.

## Tools

All inputs are objects. Omit optional keys. tools/list supplies generated schemas. Read structuredContent for results, isError and diagnostic for operation failures. Unknown tools and malformed protocol requests can return JSON-RPC errors. Full details of the document fields are in docs/writers-room.md.

| Read tool | Input and result |
|---|---|
| project_status | Empty object. Counts, statuses, revision, development issues, explicit conflicts and compiler readiness |
| project_context | focus is ID, review or production:ID. Optional limit is a section byte budget |
| entity_search | Any of kind, status, character, location, tag, season, episode, target, text. Empty lists everything |
| entity_get | id returns entity, Markdown and revision |
| episode_outline | id returns ordered plot, beat and scene rows |
| screenplay_get | id returns exact scene Fountain and revision |
| proposal_preview | id returns target, field, before, after and revision |
| continuity_check | Empty object. Current compilation result and diagnostics |
| production_list | Empty object. Local directory IDs under productions/ |
| production_verify | id verifies all payloads and returns manifest and diagnostics |
| production_diff | left and right are production directory IDs |
| narrative_state | id and at most one of initial=true, scene (before), event (after, one-based). Default final |
| narrative_trace | id, optional offset (zero-based), limit (1–100, default 50). Use next until null |

| Write tool | Input and effect |
|---|---|
| entity_put | entity object. Omit revision to create. Supply current revision to replace the full TOML document. Reformatting removes comments. Markdown is editor-owned |
| beat_reorder | id, order, revision. Change the sort key |
| screenplay_put | id, text, revision. Write a scene draft |
| proposal_apply | id, revision. Explicit acceptance of a proposed details field |
| production_capture | id. Reserve a new directory and compile all live formal inputs. Inspect success for failed attempts |
| production_reproduce | left archive and new right destination. Returns match dimensions |

Create a note with entity_put using this argument object. Reviewers should choose different IDs.

```json
{"entity":{"kind":"note","id":"pause","target":"counter","author":"Lee","category":"pacing","status":"open","details":{"observation":"Try a shorter silence?"}}}
```

On a stale write, reload the document and inspect what changed before resubmitting. The room must be initialized locally before editing. Use a development project copy when experimenting with the example.

## Resources

Use showrunner:// followed by one of the following paths. Each ID occupies one segment. No query strings, globbing or arbitrary file access. Unknown, incomplete or invalid resource requests return errors. Resources are application/json except the text/plain screenplay.

- status, entities, relationships and productions give the status, document list, directed matrix and production IDs.
- entity/{id}, context/{id}, outline/{id} and screenplay/{id} read an entity with profile, a context bundle, an episode outline or scene Fountain.
- production/{id}/manifest and production/{id}/state open a verified archive. State requires a successful result.
- production/{id}/trace returns the first 50 observations. narrative_trace pages the same stream. Each call checks manifest identity and hashes the full trace while retaining only the requested rows and one input line. Use production_verify for other files and reconstructed state.

## Prompts and skill

Each prompt takes no arguments. Select the entity or production in conversation. Run showrunner workflow show NAME for the same instructions offline.

- develop_series, develop_character and develop_relationship guide premise, motive and directed dynamics.
- break_episode, outline_episode and write_scene move from a dramatic question to beats, scenes and Fountain.
- story_pass, character_pass, dialogue_pass, comedy_pass, accessibility_pass and continuity_pass separate editorial readings from formal diagnostics.
- table_read organizes a text-only reading. production_review and compare_timelines work from recorded evidence.

Use skills/showrunner/SKILL.md directly or copy the entire skills/showrunner directory into the client's supported skill location. Invoke $showrunner in a compatible agent. The references directory is the single source for workflow show, MCP prompts and skill guidance. Rebuild after editing references. An example request is “Use $showrunner to read counter, check the five notes and propose one alternate delivery. Keep the Fountain intact.”

## Implementation references

The locked official Rust SDK rmcp 3.17.0 handles discovery, version metadata, legacy initialization and stdio framing. The fixed catalogs fit single responses. No subscriptions or logging capability are advertised. make mcp-test drives a real subprocess over both protocol lifecycles.

- https://modelcontextprotocol.io/specification/2026-07-28/basic/lifecycle
- https://modelcontextprotocol.io/specification/2026-07-28/basic/transports
- https://modelcontextprotocol.io/specification/2026-07-28/server/tools
- https://modelcontextprotocol.io/specification/2026-07-28/server/resources
- https://modelcontextprotocol.io/specification/2026-07-28/server/prompts
- https://github.com/modelcontextprotocol/rust-sdk
- https://docs.rs/rmcp/3.17.0/rmcp/
- https://developers.openai.com/codex/mcp/
