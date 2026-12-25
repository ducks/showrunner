# Production workflow

A project is editable input. A record is evidence of one execution. Keep records separate from disposable dist output. The CLI runs offline. Paths to records and -o destinations are relative to the invoking directory. -C locates a live source project.

## Operations

| Command | Result |
|---|---|
| showrunner -C project produce -o runs/a | Compile the complete project, including referenced files, into a new directory |
| showrunner inspect runs/a --json | Manifest fields and structured diagnostics |
| showrunner trace runs/a --scene meeting --character morgan | Filter observations without renumbering |
| showrunner state runs/a --initial | Initial facts, people, objects, relationships, threads and audience |
| showrunner state runs/a --event 14 --character morgan | State after compiler observation 14 |
| showrunner state runs/a --scene meeting --before --audience | Audience just before this scene in presentation order |
| showrunner state runs/a | Final state on success |
| showrunner diff runs/a runs/b --stat | Summary by category and change |
| showrunner verify runs/a --inputs-only | Check the manifest and archived input files independently |
| showrunner verify runs/a | Check full inventory, hashes, trace and reconstructed state |
| showrunner reproduce runs/a -o runs/repeat | Verify, then recompile the same inputs with the installed engine |

Use --name, --scenario, --series, --season and --episode as optional labels. Leave them unset for a standalone work. Labels do not filter scenes. Capture records --strict and --locked. The former treats warnings as blocking, the latter requires the generation lock. Reproduction reuses archived options. The CLI will never download an engine or run archived code. Use an independently obtained build for a different engine.

--json writes structured data to stdout. Trace JSON is an array. On disk the trace is JSON Lines. State uses JSON in both modes. Human trace output includes original sequence numbers, scene locations and structured actions. Add --verbose to see state changes. Live inspect character ID, inspect fact ID and diff OTHER_PROJECT retain their previous meanings.

## Failures

Exit 0 means the operation completed. An informational diff and successful integrity verification of a failed attempt both return 0. Exit 1 means a diagnostic, an invalid archive or unsuccessful compilation. Exit 2 means usage error. Request exit 3 for differing records with diff --exit-code. Reproduction reports each match independently. Use a subsequent diff --exit-code for an equality gate.

Try `showrunner -C fixtures/failure produce -o runs/failure`. E0200 stops the claim in meeting. The failed record contains the input, diagnostics and available trace. A missing, unreadable or unsafe input prevents reliable capture and leaves no record. A syntax failure can still preserve Series.toml. No successful artifacts or final state are supplied on failure. Inspect earlier available events instead. Output collisions never replace a recording.

## Trace and state semantics

Sequence numbers are one-based. Compilation starts with started and emits initialized if initial state construction succeeds. An entered row carries the episode, scene ID, source file and table line, occurrence tick, one-based presentation position and cast. Cast, requires, ensures and outcomes checks carry the condition, stage and result. An event row holds the typed action and whether it applied. A failed action has no delta. Claims do not assert truth. Diagnostic rows refer to zero-based entries in diagnostics.json. A terminal succeeded or failed row closes the log.

Story rows follow increasing at. A reveal here validates truth. Viewer information commits in the presentation pass, in authored order. This keeps temporary reducer bookkeeping out of visible history. A sequence query during presentation sees the completed story world and the audience through that row. A sequence query in story time sees the audience before the presentation pass. Trace filters select scene boundaries by cast and actions by actor or explicit transfer/trust recipient.

The scene query pairs the story cut at that scene with the audience cut at its presentation position. This also works for flashbacks. Use --before for entry and omit it for completion. A cut requires both observed boundaries. Missing cuts, pre-initialization sequences and failed final states return E0704. Data cannot answer questions about unannotated dialogue.

## Rust

The following workflow uses a directory only for initial acquisition and explicit persistence. The module doctest and tests/records.rs also exercise fully in-memory capture with InputSnapshot::from_files. Use record::InputSnapshot::from_archive for independent snapshot checking.

```rust
use showrunner::{ResultOf, record::*};
use std::path::Path;

fn experiment(project: &Path, output: &Path) -> ResultOf<Comparison> {
    let inputs = InputSnapshot::load(project, false)?;
    let run = Record::capture(inputs, Options::default())?;
    run.write_to(output)?;
    let saved = Record::open(output)?;
    saved.verify()?;
    for event in saved.trace() {
        println!("{} {:?}", event.sequence, event.step);
    }
    if saved.manifest().success {
        let world = saved.state(Boundary::Final)?;
        println!("{:?}", world.audience);
        println!("{}", saved.artifacts()["index.html"]);
    }
    let current = saved.reproduce()?;
    println!("{:?}", saved.reproduction(&current));
    Ok(compare(&saved, &current))
}
```

Use run.diagnostics() for error details. Capture returning Ok means the attempt could be recorded. Check manifest().success for compilation success. Records expose shared references. Editing requires a new input snapshot.
