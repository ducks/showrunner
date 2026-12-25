# Writing schema 1

Use UTF-8. Put root keys before any table headers. Unknown fields fail. Names are for readers. IDs are case-sensitive ASCII letters, digits, hyphen or underscore, 1–96 bytes. IDs are unique within their type across the production. Use distinct episode filenames even on case-insensitive filesystems.

Run showrunner init project and edit project/Series.toml. A title, schema, locations array, characters array and at least one scene are required. Use characters = [] for a landscape. Set seed to a nonnegative integer for variants. Optional tagline and pitch feed the static page. All data below is optional until referenced.

    facts = { signal = true, repaired = false }
    author = { signal = "Delay the audience reveal" }
    canon = ["signal"]
    objects = { key = "x" }
    deferred = ["return"]
    target_seconds = 1500
    allow = ["W0404"]
    outcomes = [{ kind = "knows", who = "x", fact = "signal" }]

Canon is an explicit record of published fact IDs. It grants no knowledge. Use false for a proposition awaiting establishment. There is no inference from the author’s notes.

## Characters and relationships

Each [[characters]] needs id, name and a declared location. Add profile prose, a world ID (default host), traits such as { patience = 45 }, goals as strings, knows as true fact IDs and beliefs such as { signal = "suspect" }. Values yes, no and suspect describe a character’s view. Integer traits from 0 through 100 are author heuristics.

    [[relationships]]
    source = "x"
    target = "y"
    trust = 60

Declare both characters separately. Reverse trust needs a separate row. Trust is an integer in 0–100 inclusive. Out-of-range changes fail in full. Follow a change from relationships.svg to the trust event in timeline.json. Character profiles stay fixed while the reducer changes location, knowledge, beliefs, goals and possessions.

## Scenes and beats

Each [[scenes]] needs id, episode, at, location and cast. An episode ID can be short. Season is an optional integer. Add act, storyline, intent and role strings. Optional seconds is the author’s estimate, default zero. Put the scene heading in the text. Use either multiline text or a project-relative source file. All event and condition arrays belong to their scene.

    requires = [{kind="true",fact="signal"}]
    events = [
      {id="listen",action={kind="learn",who="x",fact="signal"}},
      {id="answer",action={kind="require",who="x",fact="signal"}},
    ]
    ensures = [{kind="knows",who="x",fact="signal"}]

The two rows record ordered beats. IDs such as answer are stable references for line annotations. Their correspondence to Fountain is the writer’s responsibility. Use depends = ["wait"] for presentation prerequisites. Give callbacks and payoffs a role of callback or payoff. Each requires at least one earlier scene. Any scene can serve as the setup. A single setup can feed many callbacks. Optional min_gap and max_gap are inclusive index differences for every edge, with adjacent scenes at distance one.

## Commands

Use -C DIR for the production. check also accepts a positional directory. init, diff and build -o paths are relative to the invoking directory. build defaults to DIR/dist. --episode and --season compile a prefix ending with the last selected scene, including earlier screenplays for context. This preserves prior state. Production-wide outcomes apply only at the complete end. Use ensures at earlier boundaries. All external sources load before selection. Use render EPISODE to print only one screenplay.

Use --json on check or build for data on stdout. Queries already emit JSON except for render and graph, whose --json form wraps the text. --quiet suppresses success output. --verbose traces loading to stderr. --explain adds diagnostic details. --strict blocks on the first enabled warning. Exit 0 means success, 1 means an operation or validation failed and 2 indicates CLI usage. Use --help for each subcommand.

Record commands are described in docs/productions.md. For two archived directories, diff --exit-code returns 3 on a difference. For produce, season and episode flags label the record and leave all scenes in scope. Project build retains its prefix semantics.
