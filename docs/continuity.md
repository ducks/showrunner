# Continuity, knowledge and events

Consider seven separate ledgers. facts records world truth. Character knowledge records a true fact with its first learning event or null for initial knowledge. Beliefs can conflict with truth. Claims stay in the log. Audience information comes only from reveal. Author plans stay in author. Published material is marked in canon. A successful build never publishes anything.

## Evaluation order

1. Replay scenes by unique numeric at. Ties fail with E0003, even if independent. Give simultaneous writes distinct ticks in causal order. At scene entry every cast member must already be at the location. Place a move in the previous scene.
2. Evaluate world requires, apply events in array order, then check world ensures. A failed event leaves state unchanged. A failed build discards the entire attempted state.
3. Reconstruct audience knowledge by source order. Evaluate audience requires before the scene and audience ensures after its reveals. World truth of each reveal was checked at occurrence time. A flashback can show the past after a later event. replay --before and --until pair a story-time cut with a presentation cut at the same scene.
4. Check final outcomes and report warnings. Graph order always follows presentation. A missing prerequisite blocks compilation even when world facts happen to be sufficient.

## Condition and action reference

Use kind plus these fields for requires, ensures, outcomes and planner guards.

| Condition | Fields |
|---|---|
| true, audience | fact |
| knows | who, fact |
| at | who, location |
| open | thread |

An event has an id and an action table with kind and the listed fields.

| Action | Fields and effect |
|---|---|
| establish | fact becomes true |
| learn, forget | who, fact. Learning needs truth. Forgetting needs prior knowledge |
| believe | who, fact, value. Explicitly update even after learning |
| claim | who, fact, stance. truth requires knowledge. lie, guess, sarcasm, misunderstanding and ambiguous leave state unchanged |
| require | who, fact. Check at this beat. Optional nonblank exception records a reason and bypasses only this knowledge check |
| reveal | fact. Show a true fact to viewers |
| move | who, location. Change current location |
| activate | who, goal. Add a goal |
| trust | who, target, delta. Adjust the directed edge |
| transfer | who, to, object. Current owner hands an object to another character |
| open, close | thread. Open once before closing |
| save, restore | world. Save or restore that world’s character states only, one slot per world |

Actor fields who must be cast members. Targets and recipients may be off screen. Restore leaves global facts, objects, relationships, threads and viewers alone. A story-world save is a fictional action. For replay acceleration a client can instead clone State and resume applying validated events.

## Diagnostics

The compiler stops on the first blocking error. Scene diagnostics use the TOML table start and ordered event ID where available. An authored discovery is a lead for revision. It may itself be unreachable in a broken script.

| Code | Look for |
|---|---|
| E0001–E0005 | Unknown character or location, duplicate key, invalid reference, schema or file problem |
| E0100–E0102 | Missing participant, wrong location, wrong owner |
| E0200–E0202 | Unknown information, missing audience reveal, unestablished truth |
| E0300–E0303 | Broken dependency or distance, missing setup, cycle, unmet outcome |
| W0400, W0404 | Unexpected open thread or episode over target |
| E0500 | Stale or malformed lock |
| E0600–E0602 | Invalid planner input, no bounded solution, exhausted search |

Prefer deferred for a specific cliffhanger. Use allow to silence a warning code globally. Hard errors remain enabled. The analyzer makes no judgment about the quality of a joke.
