# Reading a production diff

Run make production-diff to create two independent captures. The demo changes one belief annotation. In a full diff the line below explains the final result.

    final people/morgan/beliefs/bridge-closed changed  "suspect" → "yes"

The response event is also marked changed, and its recorded effect shows the prior belief. A changed claim can appear without any change to truth. An input comment can change the input digest and recorded source lines while preserving the narrative. An engine upgrade can change the renderer manifest even when scenes remain identical.

Comparison reports schema, identities, matching dimensions, categorized changes and unchanged artifact names. Use --json for full values. --stat summarizes changes by category. An inserted event appears under event and can also contribute an effect and changed files. Categories are views of the same execution. Adding their counts does not give the number of independent causes.

## Alignment

First compare initial state. Then compare compiler observations in processing order, ignoring source line and absolute trace sequence as semantic data. A scene entry compares ticks, header and expanded text. The first unequal aligned observation gives a scene, event and actor when available. At an insertion or removal use the added or removed identifier. Identical observed prefixes can still differ at the final narrative projection. The report makes no claim that an engine revision caused an observed difference.

For complete results, map scenes and events by unique IDs. Changed scene contents appear as separate header, dialogue, chronology and event categories. Compare presentation order, story order and per-scene event order after projecting onto shared IDs. Moving an event between scenes changes its parent. Adding one event leaves all subsequent unchanged IDs aligned. Compare object fields recursively for state. Arrays and scene text have no stable line IDs and are compared as units. Changes in reveals, knowledge, beliefs, claims and transient effects remain visible even if the final state converges. Diagnostics use severity, code, available scene/event/character and an occurrence ordinal. Repeated warnings with no IDs can align ambiguously.

On a failed attempt the narrative comparison is unavailable. Only available observations, initial state, diagnostics, file inventories and provenance can be compared. No missing screenplay is interpreted as deletion of all scenes. Unsupported schemas fail verification before comparison.

Ordered indexes take O(n log n) time and O(n) space for n identifiers, plus payload traversal and copying. The first-divergence scan stops at the first unequal observation. Full records are loaded in memory. During capture, the observer serializes and compares current state after actions. For E events and state size S this costs roughly O(E × S) plus map lookups. Only changed fields persist. A state query walks the trace from the initial snapshot. Ordinary builds bypass the observer.
