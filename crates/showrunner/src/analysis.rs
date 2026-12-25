use super::*;
use serde_json::{Value, json};
/// Kahn elimination distinguishes cycles from an acyclic but reversed setup.
pub fn dependencies(p: &Production) -> ResultOf<()> {
    let positions: BTreeMap<_, _> = p
        .scenes
        .iter()
        .enumerate()
        .map(|(i, s)| (&s.id, i))
        .collect();
    let mut counts = vec![0; p.scenes.len()];
    let mut children = vec![vec![]; counts.len()];
    for (i, s) in p.scenes.iter().enumerate() {
        unique(s.depends.iter())?;
        let payoff = matches!(s.role.as_str(), "payoff" | "callback");
        if payoff && s.depends.is_empty() {
            return Err(context(
                error("E0301", "A callback or payoff needs a setup"),
                s,
            ));
        }
        for parent in &s.depends {
            let Some(&j) = positions.get(parent) else {
                return Err(context(
                    error(
                        if payoff { "E0301" } else { "E0300" },
                        format!("Missing prerequisite scene {parent}"),
                    ),
                    s,
                ));
            };
            children[j].push(i);
            counts[i] += 1;
        }
    }
    let mut ready: Vec<_> = (0..counts.len()).filter(|i| counts[*i] == 0).collect();
    while let Some(j) = ready.pop() {
        for &i in &children[j] {
            counts[i] -= 1;
            if counts[i] == 0 {
                ready.push(i)
            }
        }
    }
    if let Some(i) = counts.iter().position(|n| *n > 0) {
        return Err(context(
            error("E0302", "Blocked by a dependency cycle"),
            &p.scenes[i],
        ));
    }
    for (i, s) in p.scenes.iter().enumerate() {
        for parent in &s.depends {
            let j = positions[parent];
            if j >= i
                || s.min_gap.is_some_and(|n| i - j < n)
                || s.max_gap.is_some_and(|n| i - j > n)
            {
                return Err(context(
                    error("E0300", format!("Check order and separation from {parent}")),
                    s,
                ));
            }
        }
    }
    Ok(())
}
pub fn impact(p: &Production, id: &SceneId) -> Vec<SceneId> {
    let mut affected = BTreeSet::from([id]);
    let mut result = vec![];
    for s in &p.scenes {
        if s.depends.iter().any(|k| affected.contains(k)) {
            affected.insert(&s.id);
            result.push(s.id.clone())
        }
    }
    result
}
pub fn stats(p: &Production) -> Value {
    let mut counts = BTreeMap::new();
    let mut appearances = BTreeMap::new();
    for s in &p.scenes {
        *counts.entry(&s.episode).or_insert(0u64) += u64::from(s.seconds);
        for id in &s.cast {
            *appearances.entry(id).or_insert(0usize) += 1;
        }
    }
    json!({"scenes":p.scenes.len(),"episodes":counts.len(),"seconds_by_episode":counts,"appearances":appearances,"locations":p.scenes.iter().map(|s|&s.location).collect::<BTreeSet<_>>().len(),"events":p.scenes.iter().map(|s|s.events.len()).sum::<usize>()})
}
pub fn lint(p: &Production, state: &State) -> Vec<Diagnostic> {
    let mut result = vec![];
    let mut warn = |code, msg: String| {
        if !p.allow.contains(code) {
            let mut d = error(code, msg);
            d.severity = "warning";
            d.suggestion = "Review the intent or configure this lint.".into();
            result.push(*d)
        }
    };
    for t in state.threads.difference(&p.deferred) {
        warn("W0400", format!("Thread {t} remains open"))
    }
    if let Some(limit) = p.target_seconds {
        for (id, n) in stats(p)["seconds_by_episode"].as_object().unwrap() {
            if n.as_u64().unwrap() > limit {
                warn("W0404", format!("{id} exceeds {limit} seconds"))
            }
        }
    }
    result
}
pub fn timeline(p: &Production, who: Option<&CharacterId>) -> Vec<Value> {
    let mut scenes: Vec<_> = p
        .scenes
        .iter()
        .enumerate()
        .filter(|(_, s)| who.is_none_or(|w| s.cast.contains(w)))
        .collect();
    scenes.sort_by_key(|(_, s)| s.at);
    scenes.into_iter().map(|(i,s)|json!({"presentation":i+1,"at":s.at,"episode":s.episode,"scene":s.id,"cast":s.cast,"events":s.events})).collect()
}
/// Exact field changes keyed by semantic paths. Arrays are compared as units.
pub fn diff(a: &Compiled, b: &Compiled) -> Value {
    fn flatten(c: &Compiled) -> Value {
        let mut v = json!(&c.state);
        v["scenes"] = json!(
            c.production
                .scenes
                .iter()
                .map(|s| (&s.id, s))
                .collect::<BTreeMap<_, _>>()
        );
        v["order"] = json!(
            c.production
                .scenes
                .iter()
                .map(|s| &s.id)
                .collect::<Vec<_>>()
        );
        v["outcomes"] = json!(c.production.outcomes);
        v["canon"] = json!(c.production.canon);
        v
    }
    fn walk(path: String, a: Option<&Value>, b: Option<&Value>, changes: &mut Vec<Value>) {
        if a == b {
            return;
        }
        if let (Some(Value::Object(x)), Some(Value::Object(y))) = (a, b) {
            for k in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                walk(format!("{path}/{k}"), x.get(k), y.get(k), changes)
            }
        } else {
            changes.push(json!({"path":path,"before":a,"after":b,"change":if a.is_none(){"added"}else if b.is_none(){"removed"}else{"changed"}}))
        }
    }
    let mut changes = vec![];
    walk(
        String::new(),
        Some(&flatten(a)),
        Some(&flatten(b)),
        &mut changes,
    );
    json!(changes)
}
