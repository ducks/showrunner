# Showrunner

**Stories as code.** Reproducible fiction.

Showrunner is a deterministic narrative compiler, Rust library and command-line tool. It checks continuity across scenes, tracks who knows what, and renders annotated productions to Fountain, JSON, Markdown, SVG and offline HTML.

The engine keeps world facts, character knowledge, beliefs, claims and audience reveals separate. Story time and presentation order can differ. A line can be a guess, a lie or a statement that requires evidence. You supply those annotations. The compiler checks them without interpreting the prose.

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

- docs/configuration.md covers the input format and CLI.
- docs/continuity.md explains event ordering, state and diagnostics.
- docs/architecture.md and docs/architecture/determinism.md describe compilation and reproducibility.
- docs/rendering.md lists generated files.
- docs/generation.md covers seeded variants and approved content locks.
- docs/narrative-planning.md describes experimental bounded search.

Run `make help` for development targets and `make bench` for synthetic workloads. This repository contains the engine, technical documentation and synthetic tests. Keep authoring data and generated files separate from the engine.

## Licensing

The software license is undecided. No license is granted for redistribution.
