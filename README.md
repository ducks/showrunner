# Showrunner

**Stories as code.** Reproducible fiction.

Showrunner is a deterministic narrative compiler, Rust library and command-line tool. It checks continuity across scenes, tracks who knows what, and renders annotated productions to Fountain, JSON, Markdown, SVG and offline HTML.

The engine keeps world facts, character knowledge, beliefs, claims and audience reveals separate. Story time and presentation order can differ. A line can be a guess, a lie or a statement that requires evidence. You supply those annotations. The compiler checks them without interpreting the prose.

## Start in the writers’ room

A premise can come before the screenplay. Keep creative documents, notes and proposals in development/. Only explicitly authored compiler inputs determine the fictional world. Work offline with a text editor or connect an agent through the optional stdio server.

```sh
make writers-room-demo
sr=target/debug/showrunner
"$sr" -C fixtures/room develop outline teaser
"$sr" -C fixtures/room context counter
"$sr" -C fixtures/room develop preview quiet
"$sr" workflow show write_scene
"$sr" -C ../my-story develop init
```

Edit ../my-story/development/spec.toml. Add characters and scenes as ordinary files. See docs/writers-room.md for a complete first scene, docs/mcp.md for the optional adapter and skills/showrunner/SKILL.md for the portable writing skill. The synthetic room fixture keeps the source separate from editorial notes and a delivery proposal.

## Try the CLI

Use the pinned Rust toolchain or enter the development environment with `nix develop`.

```sh
make check smoke
cargo install --locked --path crates/showrunner
showrunner init ../my-project
cd ../my-project
showrunner check
showrunner build
```

Edit Series.toml to add characters and scenes. Set text inline or point source to a Fountain file. Open dist/index.html after a build. Use a separate directory or repository for your own productions.

## Capture and compare productions

A production record preserves the exact sources, build identity, trace, diagnostics and rendered files for one execution. Running `build` still writes replaceable output. Running `produce` always requires a new destination.

Try `make production-demo` for the complete experiment, or run these commands from the repository root.

```sh
make build
sr=target/debug/showrunner
lab=$(mktemp -d)
cp -R fixtures/harbor "$lab/source"
"$sr" -C "$lab/source" produce --scenario crossing -o "$lab/a"
"$sr" inspect "$lab/a"
"$sr" trace "$lab/a" --scene meeting --character morgan
"$sr" state "$lab/a" --event 14 --character morgan
"$sr" state "$lab/a" --scene meeting --before --audience

sed 's/value="suspect"/value="yes"/' fixtures/harbor/Series.toml > "$lab/source/Series.toml"
"$sr" -C "$lab/source" produce --scenario crossing -o "$lab/b"
"$sr" diff "$lab/a" "$lab/b"
"$sr" verify "$lab/a"
"$sr" verify "$lab/b"

mv "$lab/source" "$lab/relocated"
"$sr" reproduce "$lab/a" -o "$lab/repeat"
"$sr" diff "$lab/a" "$lab/repeat" --exit-code
```

The bridge is closed in both versions. Ines knows at the start and Alex learns from the radio. The first divergence occurs in the meeting, at the response event. Morgan moves from suspicion to belief in the alternate result. Neither response grants knowledge. The replay uses the baseline archive even after the source project moves.

Use `--json` for tooling. The final comparison should report identical productions when the engine and inputs match. A clean source revision is required to report an exact provenance match. Verification alone establishes internal consistency. See docs/productions.md for failure records, inspection boundaries and the Rust API.

## See a continuity error

This synthetic test requires a fact before the actor has learned it. Run from the repository root after `make build`.

```sh
dir=$(mktemp -d)
cp crates/showrunner/tests/order.toml "$dir/Series.toml"
target/debug/showrunner -C "$dir" check --json
```

The command exits 1 with E0200. Reverse the two event rows in the temporary file and run it again. The check now passes.

## Embed the library

```rust
use showrunner::{compile, load, render, ResultOf};
use std::{collections::BTreeMap, path::Path};

fn build(root: &Path) -> ResultOf<BTreeMap<String, String>> {
    let compiled = compile(load(root)?)?;
    Ok(render::artifacts(&compiled))
}
```

For local development use a Cargo path dependency on crates/showrunner. Run `make docs` to build the API reference. The compiler works offline without a model or an external service.

## Technical guides

- docs/production-format.md defines archive layout, identity, integrity and build provenance.
- docs/production-comparison.md explains semantic alignment and divergence.
- docs/configuration.md covers the input format and CLI.
- docs/continuity.md explains event ordering, state and diagnostics.
- docs/architecture.md and docs/architecture/determinism.md describe compilation and reproducibility.
- docs/rendering.md lists generated files.
- docs/generation.md covers seeded variants and approved content locks.
- docs/narrative-planning.md describes experimental bounded search.

Run `make help` for development targets and `make bench` for synthetic workloads. This repository contains the engine, technical documentation, synthetic tests and generic workflow fixtures. Keep authoring data and generated files separate from the engine.

## Licensing

The software license is undecided. No license is granted for redistribution.
