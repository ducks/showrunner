use super::*;
pub fn fountain(p: &Production, id: &EpisodeId) -> String {
    let mut scenes = p.scenes.iter().filter(|s| s.episode == *id).peekable();
    let mut out = if scenes.peek().is_some_and(|s| s.text.starts_with("Title: ")) {
        String::new()
    } else {
        format!("Title: {}\n\n", p.title)
    };
    for s in scenes {
        out.push_str(&s.text);
        if !out.ends_with('\n') {
            out.push('\n')
        }
        out.push('\n')
    }
    out
}
pub fn artifacts(c: &Compiled) -> BTreeMap<String, String> {
    let mut files = BTreeMap::from([("production.json".into(), json(c))]);
    for s in &c.production.scenes {
        files
            .entry(format!("{}.fountain", s.episode))
            .or_insert_with(|| fountain(&c.production, &s.episode));
    }
    files.insert(
        "timeline.json".into(),
        json(&analysis::timeline(&c.production, None)),
    );
    files.insert(
        "continuity.json".into(),
        json(&serde_json::json!({"warnings":c.warnings,"open":c.state.threads})),
    );
    files.insert("stats.json".into(), json(&analysis::stats(&c.production)));
    for (name, data) in [
        ("relationships.svg", svg(c, true)),
        ("dependencies.svg", svg(c, false)),
        ("index.html", pitch(&c.production)),
        ("continuity.md", report(c)),
    ] {
        files.insert(name.into(), data);
    }
    let hashes: BTreeMap<_, _> = files
        .iter()
        .map(|(k, v)| (k, blake3::hash(v.as_bytes()).to_hex().to_string()))
        .collect();
    let manifest = json(
        &serde_json::json!({"compiler":env!("CARGO_PKG_VERSION"),"algorithm":1,"blake3":hashes}),
    );
    files.insert("manifest.json".into(), manifest);
    files
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
/// One labelled edge per row keeps reciprocal and long-distance links legible.
pub fn edges(c: &Compiled, relationships: bool) -> Vec<(String, String, String)> {
    if relationships {
        c.state
            .relationships
            .iter()
            .map(|r| {
                (
                    r.source.to_string(),
                    r.target.to_string(),
                    format!("trust {}", r.trust),
                )
            })
            .collect()
    } else {
        c.production
            .scenes
            .iter()
            .flat_map(|s| {
                s.depends.iter().map(|d| {
                    (
                        d.to_string(),
                        s.id.to_string(),
                        if s.role.is_empty() {
                            "requires".into()
                        } else {
                            s.role.clone()
                        },
                    )
                })
            })
            .collect()
    }
}
pub fn svg(c: &Compiled, relationships: bool) -> String {
    let rows = edges(c, relationships);
    let height = 72 + rows.len() * 54;
    let title = if relationships {
        "Directional trust"
    } else {
        "Setup and consequence"
    };
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 840 {height}" role="img"><title>{title}</title>
<rect width="100%" height="100%" fill="#12222a"/><g font-family="monospace" font-size="16" fill="#f2f4e6"><text x="24" y="34">{title} · {} links</text>
"##,
        rows.len()
    );
    for (i, (a, b, label)) in rows.iter().enumerate() {
        let y = 76 + 54 * i;
        out += &format!(
            r##"<g transform="translate(0 {y})"><rect x="22" y="-21" width="270" height="38" rx="5" fill="#22404a"/><rect x="548" y="-21" width="270" height="38" rx="5" fill="#22404a"/><text x="35" y="4">{}</text><path d="M292 0 H546 l-9 -5 v10 l9 -5" stroke="#8bddba" fill="#8bddba"/><text x="420" y="-7" text-anchor="middle" fill="#8bddba">{}</text><text x="561" y="4">{}</text></g>
"##,
            escape(a),
            escape(label),
            escape(b)
        );
    }
    out + "</g></svg>\n"
}
pub fn report(c: &Compiled) -> String {
    let mut out = format!(
        "# {} · continuity\n\n{} scenes passed. {} warnings.\n\n",
        c.production.title,
        c.production.scenes.len(),
        c.warnings.len()
    );
    for w in &c.warnings {
        out += &format!("- {w}\n")
    }
    for t in &c.state.threads {
        out += &format!("- Open thread · {t}\n")
    }
    for s in &c.production.scenes {
        out += &format!(
            "\n## {} / {}\n\n{} ({} s)\n",
            s.episode, s.id, s.intent, s.seconds
        );
        for e in &s.events {
            out += &format!("\n- {} · {}\n", e.id, describe(&c.production, &e.action))
        }
    }
    out
}
pub fn pitch(p: &Production) -> String {
    let mut out = format!(
        include_str!("pitch.html"),
        title = escape(&p.title),
        tagline = escape(&p.tagline),
        pitch = escape(&p.pitch)
    );
    for ch in &p.characters {
        out += &format!(
            "<dt>{}</dt><dd>{}</dd>\n",
            escape(&ch.name),
            escape(&ch.profile)
        )
    }
    out += "</dl><h2 id=\"issues\">ISSUES.md · Screenplays</h2>";
    let mut seen = BTreeSet::new();
    for s in &p.scenes {
        if seen.insert(&s.episode) {
            out += &format!(
                "<article><a href=\"{}.fountain\">{}</a><p>{}</p><details><summary>Read screenplay</summary><pre>{}</pre></details></article>",
                s.episode,
                s.episode,
                escape(&s.intent),
                escape(&fountain(p, &s.episode))
            )
        }
    }
    out + "</main><footer><a href=\"dependencies.svg\">Scene dependencies</a> · <a href=\"relationships.svg\">Relationships</a></footer></html>\n"
}

fn describe(p: &Production, action: &Action) -> String {
    use Action::*;
    let name = |id: &CharacterId| {
        p.characters
            .iter()
            .find(|c| c.id == *id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    match action {
        Establish { fact } => format!("The world establishes {fact}."),
        Learn { who, fact } => format!("{} learns {fact}.", name(who)),
        Forget { who, fact } => format!("{} forgets {fact}.", name(who)),
        Believe { who, fact, value } => format!(
            "{} now {} {fact}.",
            name(who),
            match value {
                Belief::Yes => "believes",
                Belief::No => "rejects",
                Belief::Suspect => "suspects",
            }
        ),
        Claim { who, fact, stance } => format!("{} speaks about {fact} ({stance:?}).", name(who)),
        Require {
            who,
            fact,
            exception,
        } => match exception {
            Some(reason) => format!(
                "{} references {fact} under an exception ({reason}).",
                name(who)
            ),
            None => format!("{} can reference {fact}.", name(who)),
        },
        Reveal { fact } => format!("Viewers learn {fact}."),
        Move { who, location } => format!("{} moves to {location}.", name(who)),
        Trust { who, target, delta } => format!(
            "{} changes trust in {} by {delta:+}.",
            name(who),
            name(target)
        ),
        Transfer { who, to, object } => format!("{} gives {object} to {}.", name(who), name(to)),
        Open { thread } => format!("Open thread {thread}."),
        Close { thread } => format!("Resolve thread {thread}."),
        Activate { who, goal } => format!("{} takes up the goal {goal}.", name(who)),
        Save { world } => format!("Save character states in {world}."),
        Restore { world } => format!("Restore character states in {world}."),
    }
}
