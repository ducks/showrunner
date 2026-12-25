# Determinism contract · schema 1, algorithm 1

For identical normalized source, approved content, root seed, algorithm and compiler version, dependency lock and target environment, the canonical artifact map must have identical filenames and bytes. Test scope is x86_64 Linux. Nix pins a toolchain separately from rustup. Other platforms, executable bytes, tar metadata, font rasterization and benchmark timings are outside the demonstrated contract.

- Reproducibility means repeated builds in distinct directories agree. The CLI tests compare every emitted file. No globbing, wall clock, random UUID, OS path, threads or service calls contribute to these bytes.
- Locality means adding an unrelated scene consumes no other draw. Changing an earlier transfer, revelation or move can legitimately invalidate later work.
- Idempotence means repeating a successful build leaves authored inputs alone and produces the same manifest. Diff against self returns an empty list.
- Referential stability means IDs survive seed and display-name changes. BTreeMap and BTreeSet supply key order. Locations, cast, dependencies, directed relationship pairs, characters and planner choices normalize before serialization. Source scene order, event order, choice lists and guard order are meaningful.
- Canonical equality compares the exact UTF-8 encoding. Pretty serde_json with two-space indentation, struct field order, sorted map keys and one final LF defines this project encoding. TOML and Fountain source CRLF become LF. Approved replacement text preserves exact UTF-8 bytes. The manifest hashes each payload except itself using BLAKE3. Diagnostics with source positions can move when text moves.
- Narrative consistency is a separate predicate. See tests/production.rs for cases where small valid edits make the story invalid. The first blocking error is deterministic for identical input order. Warnings use thread and episode order.

Trust and traits use bounded integers. Time uses integer ticks and unsigned seconds. No floating point enters the reducer. See docs/generation.md for the draw algorithm. Change algorithm versions and review snapshots before altering ordering, numeric semantics or generation. Run make test-determinism and make check.

For production records, the exact source bytes, including comments and original line endings, contribute to input identity. A distinct digest measures the compiled narrative projection. See docs/production-format.md for coverage, build provenance and limitations.
