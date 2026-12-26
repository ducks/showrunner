# Reading a build

A direct build writes to the production’s dist unless -o is given. Open index.html locally. Expand any episode or follow its relative Fountain link. Reading works without scripts. The optional theme control remembers a preference when browser storage is available.

| Artifact | Use |
|---|---|
| EPISODE.fountain | Title page plus scene bodies in presentation order |
| production.json | Normalized material, resolved lines, event log, state and selections |
| continuity.md, continuity.json | Scene ledger, open obligations and warnings. Failed checks return diagnostics separately |
| timeline.json | Story order with original presentation positions |
| relationships.svg, dependencies.svg | Directed edge per row. Trust is final. Dependencies run from setup to consumer |
| stats.json | Distinct episodes and used locations, scenes, appearances, event count and seconds by episode |
| manifest.json | Compiler version, algorithm and payload digests |

Each cast listing counts one appearance. Seconds sum author estimates. These figures measure the written excerpt only. No inference from page length or speech speed is involved.

Showrunner keeps a leading Title: field in the first scene and otherwise concatenates Fountain after a generated title field, preserving authored headings, Unicode, action, cues, parentheticals, notes, transitions, numbers and page breaks. It inserts a blank separator at scene boundaries. Use a Fountain editor for pagination. A dependable PDF target needs pinned fonts, line wrapping, split dialogue and visual review of page breaks. No PDF or FDX renderer ships here.
