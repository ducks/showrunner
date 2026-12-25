# Production directories · version 1

    manifest.json
    inputs/Series.toml
    inputs/<referenced text and approved files>
    inputs/Series.lock                   when locked
    diagnostics.json
    trace/events.jsonl
    trace/initial.json                   when initialization succeeded
    artifacts/production.json            normalized narrative and final state
    artifacts/manifest.json              ordinary renderer manifest
    artifacts/<other renderer files>

Successful records preserve the build artifact map exactly. Failed records omit artifacts entirely. The outer manifest includes schema_version, id, success, metadata, engine, execution, file indexes, digests, errors and warnings. For details run showrunner inspect RECORD --json. Unknown versions fail with E0701. No silent upgrades.

## Identity and canonical bytes

All payloads use UTF-8. File digests are lowercase BLAKE3 of exact bytes. Unless otherwise specified structured values use the project pretty serde_json representation plus LF. Struct fields use declaration order, map keys use sorted order, and sequence order is significant. Trace rows use compact JSON and one LF each. This is a versioned project encoding. Preserve whitespace when moving an archive.

- inputs and artifacts map slash-separated relative paths to exact file digests. input_digest hashes the JSON inputs map. Comments, line endings and meaningful path names count. Filesystem location, enumeration, timestamps and ownership do not.
- engine_digest hashes the engine object. execution_digest hashes execution, including algorithm 1, the source seed, lock mode and strict mode. The existing selector defaults to seed 0. An unavailable seed after a parse failure is null.
- narrative_digest hashes a JSON pair. The first element is a JSON object containing production and state from artifacts/production.json. Exclude seed, target_seconds, allow, planning, author, pitch, tagline and each scene’s source and variants. Retain expanded text, events and their order. The second element is the ordered list of [phase, step, changes] for rows with nonempty state effects. This separates narrative equality from generator settings, source formatting and renderer versions. Failed attempts have no narrative digest.
- trace_digest, initial_digest and diagnostics_digest cover the corresponding exact files. A missing initial state has null digest. Deltas use object path segments with before and after values. Omission means missing, distinct from an explicit null. Arrays change as units.
- id hashes the complete canonical outer manifest with the id field omitted. It covers labels, success, provenance, configuration, diagnostic counts and all indexed payloads without a cycle. Labels change record identity while leaving narrative equality intact. There are no operational timestamps, random record IDs or host paths.

## Build identity

Cargo supplies package name and version. build.rs checks Git at the engine workspace during compilation only, with an engine-source membership check. It never queries the runtime project repository. Source archives may report null revision and dirty values. The dirty flag is an observation when the build script ran. Cargo can reuse cached results for unrelated working-tree changes.

source_digest fingerprints the package manifest, build script, regular files below src and available workspace Cargo.toml and Cargo.lock. For each sorted relative path the hash receives a little-endian u64 path byte length, slash-separated UTF-8 path and raw 32-byte BLAKE3 file hash. This helps distinguish local builds. It cannot recover modified source, toolchains, dependency code or compiler flags. Preserve these independently for historical work.

Supply SHOWRUNNER_REVISION as a full 40- or 64-hex revision and optionally SHOWRUNNER_DIRTY as true or false during cargo build or as Docker build arguments. For example, on a verified clean checkout use:

    SHOWRUNNER_REVISION="$(git rev-parse HEAD)" SHOWRUNNER_DIRTY=false cargo build --locked --release

CI supplies the checkout SHA. The Nix package uses flake revision attributes when present. A source-only build can omit both. Overrides are assertions by the builder. Exact provenance comparison requires matching engine objects with known clean revisions. Different objects report false. Equal unknown or dirty identities report null even when all artifacts match. No binary equivalence or historical execution is implied.

## Filesystem policy

The loader buffers each distinct file requested by the project resolver once, then compiles those bytes. It preserves UTF-8 before the compiler’s existing line-ending normalization. Capture accepts Series.toml, optional Series.lock and declared .fountain, .txt and .md inputs. Use portable forward slashes. Asset paths are relative to the selected project root, which is resolved once. Links below it and links in archive paths are rejected. Use absolute paths instead of parent traversal. Hidden components, reserved device names, output and cache trees, common credential names, case collisions and ambiguous separators are rejected. Only declare intentional narrative inputs. Content cannot be classified as secret by its name alone.

A writer exclusively creates a new output directory, writes payloads and renames the pending manifest into place last. Interrupted directories without a valid manifest are incomplete. Use a new destination and review any remnants manually. This protocol is for ordinary local filesystems. It assumes a trusted parent and no concurrent hostile filesystem mutation. It does not provide a power-loss durability guarantee or OS-level write protection.

Verification checks the version, canonical manifest encoding, relative paths, identity, declared payloads, unexpected files, trace numbering, diagnostic indexes, terminal status, nested renderer hashes and final state reconstructed from deltas. It neither recompiles nor accesses the network. Inputs-only verification checks manifest integrity and the input subtree independently. A party who can rewrite the archive can also regenerate its hashes. Verification provides consistency, not authentication. Treat scripts, HTML and all archived data as untrusted when exchanging records.

Reproducible compilation uses explicit authored events and selected text. Reproducible autonomous execution would additionally require decision policies, observations and every outside response. No such runtime is implemented.
