# Architecture and domain model

A single workspace package has two entry points. src paths below are relative to crates/showrunner. Use the library without a CLI process.

```rust
use showrunner::{compile, load, render, ResultOf};
use std::path::Path;

fn screenplay(dir: &Path) -> ResultOf<String> {
    let show = compile(load(dir)?)?;
    let p = &show.production;
    Ok(render::fountain(p, &p.scenes[0].episode))
}
```

| Boundary | Input → output | Failure or invariant |
|---|---|---|
| lib::parse | TOML → Production with scene spans | E0005, schema 1 and portable typed IDs |
| lib::load | project → Production with files resolved | Source names stay relative |
| resolve | Production → checked structural references | Distinct casts, IDs, locations and bounded traits |
| analysis::dependencies | ordered Scene list → checked DAG | Kahn traversal, presentation and gap checks |
| State::initial | facts and characters → State | Evidence, ownership, directional relationships |
| state::replay | ordered events → world and audience projections | Preconditions before mutation, postconditions after |
| generation::expand | author templates → expanded scene text and selection records | Local choices and approved inputs |
| analysis::lint | final state → suggestions | Open threads and time budgets |
| compile | Production → Compiled | Normalized production, state, warnings and selections |
| render::artifacts | Compiled → ordered file map | Pure UTF-8 strings and content hashes |
| main | commands → file effects and exit status | Lock verification and staged writes |

The typed Production is the authoring IR. Compiled owns a normalized projection with expanded dialogue. Retain the original Production when editing or recompiling. parse alone handles embedded text. Use load for external files. Programmatic callers should use ID TryFrom and resolve before calling lower-level helpers. Replay checks event-specific references when encountered. No scheduling, network reads or filesystem writes occur inside compile.

Episode and season are grouping keys on scenes. Acts, storyline and intent remain optional. Scene IDs carry dependency edges across these groups. Beat annotations are the ordered Event records. A named setup is a scene, so one scene can support multiple jokes. Fine-grained joke IDs within a scene are future work.

## Source changes and branches

Use a Git worktree for an alternate cut. Run showrunner -C original diff alternate. The result reports added, changed and removed paths over final state, scenes, order, canon and outcomes. Arrays compare as units. An empty list means equality of those projections. Use Git for ancestry, source wording and uncompiled alternatives. To assess a proposed cut before deleting a scene, run impact on the valid original.

## Interfaces for editors

A Neovim command can run showrunner check --json on save, decode stdout with vim.json.decode and set a quickfix entry using file, line, code and message. Exit 1 carries a diagnostic. Resolve file against the project root. A future language server can keep the same identities for jumps to discoveries. Tree-sitter can handle syntax, while semantic diagnostics, MCP queries and interactive inspection should call the library. The optional stdio adapter now exposes the room and compiler. An editor server remains future work.

## Immutable executions

The optional record module surrounds the same parse, resolve, compile and render functions. InputSnapshot buffers the actual source reads. record::Recorder receives observations from the live reducer. Ordinary compile and replay call the identical functions without allocating an event log. The constructor returns a Record for a failed compiler attempt when the snapshot was obtainable. Storage, integrity checks and semantic comparison are separate modules. See docs/decisions/001-records.md.
