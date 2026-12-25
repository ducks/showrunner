//! Story time transitions and the separate viewer projection.
use super::*;
use record::{Phase, Recorder, Step};
pub fn host() -> WorldId {
    WorldId("host".into())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Belief {
    Yes,
    No,
    Suspect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    Truth,
    Lie,
    Guess,
    Sarcasm,
    Misunderstanding,
    Ambiguous,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relationship {
    pub source: CharacterId,
    pub target: CharacterId,
    pub trust: i16,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    True {
        fact: FactId,
    },
    Knows {
        who: CharacterId,
        fact: FactId,
    },
    Audience {
        fact: FactId,
    },
    At {
        who: CharacterId,
        location: LocationId,
    },
    Open {
        thread: ThreadId,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: EventId,
    pub action: Action,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Establish {
        fact: FactId,
    },
    Learn {
        who: CharacterId,
        fact: FactId,
    },
    Forget {
        who: CharacterId,
        fact: FactId,
    },
    Believe {
        who: CharacterId,
        fact: FactId,
        value: Belief,
    },
    Claim {
        who: CharacterId,
        fact: FactId,
        stance: Stance,
    },
    Require {
        who: CharacterId,
        fact: FactId,
        #[serde(default)]
        exception: Option<String>,
    },
    Reveal {
        fact: FactId,
    },
    Move {
        who: CharacterId,
        location: LocationId,
    },
    Trust {
        who: CharacterId,
        target: CharacterId,
        delta: i16,
    },
    Transfer {
        who: CharacterId,
        to: CharacterId,
        object: ObjectId,
    },
    Open {
        thread: ThreadId,
    },
    Close {
        thread: ThreadId,
    },
    Activate {
        who: CharacterId,
        goal: String,
    },
    Save {
        world: WorldId,
    },
    Restore {
        world: WorldId,
    },
}
impl Action {
    pub fn actor(&self) -> Option<&CharacterId> {
        use Action::*;
        match self {
            Learn { who, .. }
            | Forget { who, .. }
            | Believe { who, .. }
            | Claim { who, .. }
            | Require { who, .. }
            | Move { who, .. }
            | Trust { who, .. }
            | Transfer { who, .. }
            | Activate { who, .. } => Some(who),
            _ => None,
        }
    }
    pub fn fact(&self) -> Option<&FactId> {
        use Action::*;
        match self {
            Establish { fact }
            | Learn { fact, .. }
            | Forget { fact, .. }
            | Believe { fact, .. }
            | Claim { fact, .. }
            | Require { fact, .. }
            | Reveal { fact } => Some(fact),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub location: LocationId,
    pub world: WorldId,
    pub knowledge: BTreeMap<FactId, Option<EventId>>,
    pub beliefs: BTreeMap<FactId, Belief>,
    pub goals: BTreeSet<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub people: BTreeMap<CharacterId, Person>,
    pub facts: BTreeMap<FactId, bool>,
    pub audience: BTreeSet<FactId>,
    pub objects: BTreeMap<ObjectId, CharacterId>,
    pub relationships: Vec<Relationship>,
    pub threads: BTreeSet<ThreadId>,
    pub saves: BTreeMap<WorldId, BTreeMap<CharacterId, Person>>,
}
fn missing(id: impl fmt::Display) -> Box<Diagnostic> {
    error("E0004", format!("Unknown reference {id}"))
}
fn knowledge(who: &CharacterId, fact: &FactId) -> Box<Diagnostic> {
    let mut d = error("E0200", format!("{who} does not know {fact} yet"));
    d.character = Some(who.clone());
    d.fact = Some(fact.clone());
    d.suggestion = "Move the discovery earlier or mark this claim as a guess.".into();
    d
}
impl State {
    pub fn initial(p: &Production) -> ResultOf<Self> {
        let mut people = BTreeMap::new();
        for c in &p.characters {
            for fact in &c.knows {
                if p.facts.get(fact) != Some(&true) {
                    return Err(error(
                        "E0202",
                        format!("{} cannot know unestablished {fact}", c.id),
                    ));
                }
            }
            for f in c.beliefs.keys() {
                if !p.facts.contains_key(f) {
                    return Err(missing(f));
                }
            }
            people.insert(
                c.id.clone(),
                Person {
                    location: c.location.clone(),
                    world: c.world.clone(),
                    knowledge: c.knows.iter().map(|f| (f.clone(), None)).collect(),
                    beliefs: c.beliefs.clone(),
                    goals: c.goals.clone(),
                },
            );
        }
        for f in p.canon.iter().chain(p.author.keys()) {
            if !p.facts.contains_key(f) {
                return Err(missing(f));
            }
        }
        for owner in p.objects.values() {
            if !people.contains_key(owner) {
                return Err(missing(owner));
            }
        }
        let mut relationships = p.relationships.clone();
        relationships.sort_by_key(|r| (r.source.clone(), r.target.clone()));
        let mut seen = BTreeSet::new();
        for r in &relationships {
            if !people.contains_key(&r.source)
                || !people.contains_key(&r.target)
                || !(0..=100).contains(&r.trust)
                || !seen.insert((&r.source, &r.target))
            {
                return Err(error("E0005", "Invalid or duplicate directional trust"));
            }
        }
        Ok(Self {
            people,
            relationships,
            objects: p.objects.clone(),
            facts: p.facts.clone(),
            audience: BTreeSet::new(),
            threads: BTreeSet::new(),
            saves: BTreeMap::new(),
        })
    }
    pub fn check(&self, c: &Condition) -> ResultOf<()> {
        use Condition::*;
        match c {
            Knows { who, fact } => {
                if !self.facts.contains_key(fact) {
                    return Err(missing(fact));
                }
                if !self
                    .people
                    .get(who)
                    .ok_or_else(|| missing(who))?
                    .knowledge
                    .contains_key(fact)
                {
                    return Err(knowledge(who, fact));
                }
            }
            True { fact } if !*self.facts.get(fact).ok_or_else(|| missing(fact))? => {
                return Err(error("E0202", format!("{fact} is not established")));
            }
            Audience { fact } if !self.audience.contains(fact) => {
                return Err(error("E0201", format!("Viewers have not learned {fact}")));
            }
            At { who, location }
                if self.people.get(who).ok_or_else(|| missing(who))?.location != *location =>
            {
                return Err(error("E0101", format!("{who} is not at {location}")));
            }
            Open { thread } if !self.threads.contains(thread) => {
                return Err(error("E0303", format!("Expected open thread {thread}")));
            }
            _ => {}
        }
        Ok(())
    }
    /// Validate before the single commit point of each action.
    pub fn apply(&mut self, e: &Event) -> ResultOf<()> {
        use Action::*;
        if let Some(w) = e.action.actor()
            && !self.people.contains_key(w)
        {
            return Err(missing(w));
        }
        if let Some(f) = e.action.fact()
            && !self.facts.contains_key(f)
        {
            return Err(missing(f));
        }
        match &e.action {
            Establish { fact } => {
                self.facts.insert(fact.clone(), true);
            }
            Learn { who, fact } => {
                self.check(&Condition::True { fact: fact.clone() })?;
                self.people
                    .get_mut(who)
                    .unwrap()
                    .knowledge
                    .entry(fact.clone())
                    .or_insert(Some(e.id.clone()));
            }
            Forget { who, fact } => {
                if self
                    .people
                    .get_mut(who)
                    .unwrap()
                    .knowledge
                    .remove(fact)
                    .is_none()
                {
                    return Err(knowledge(who, fact));
                }
            }
            Believe { who, fact, value } => {
                self.people
                    .get_mut(who)
                    .unwrap()
                    .beliefs
                    .insert(fact.clone(), *value);
            }
            Claim {
                who,
                fact,
                stance: Stance::Truth,
            }
            | Require {
                who,
                fact,
                exception: None,
            } => self.check(&Condition::Knows {
                who: who.clone(),
                fact: fact.clone(),
            })?,
            Require {
                exception: Some(reason),
                ..
            } if reason.trim().is_empty() => {
                return Err(error("E0005", "An exception needs a reason"));
            }
            Require { .. } | Claim { .. } => {}
            Reveal { fact } => {
                self.check(&Condition::True { fact: fact.clone() })?;
                self.audience.insert(fact.clone());
            }
            Move { who, location } => self.people.get_mut(who).unwrap().location = location.clone(),
            Activate { who, goal } => {
                self.people.get_mut(who).unwrap().goals.insert(goal.clone());
            }
            Trust { who, target, delta } => {
                let r = self
                    .relationships
                    .iter_mut()
                    .find(|r| r.source == *who && r.target == *target)
                    .ok_or_else(|| missing(target))?;
                r.trust = r
                    .trust
                    .checked_add(*delta)
                    .filter(|v| (0..=100).contains(v))
                    .ok_or_else(|| error("E0005", "Trust must stay in 0..100"))?;
            }
            Transfer { who, to, object } => {
                if !self.people.contains_key(to) {
                    return Err(missing(to));
                }
                if self.objects.get(object) != Some(who) {
                    return Err(error("E0102", format!("{who} does not own {object}")));
                }
                self.objects.insert(object.clone(), to.clone());
            }
            Open { thread } => {
                if !self.threads.insert(thread.clone()) {
                    return Err(error("E0300", format!("{thread} already open")));
                }
            }
            Close { thread } => {
                if !self.threads.remove(thread) {
                    return Err(missing(thread));
                }
            }
            Save { world } => {
                let residents: BTreeMap<_, _> = self
                    .people
                    .iter()
                    .filter(|(_, p)| p.world == *world)
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if residents.is_empty() {
                    return Err(missing(world));
                }
                self.saves.insert(world.clone(), residents);
            }
            Restore { world } => self
                .people
                .extend(self.saves.get(world).ok_or_else(|| missing(world))?.clone()),
        }
        Ok(())
    }
}
pub fn context(mut d: Box<Diagnostic>, s: &Scene) -> Box<Diagnostic> {
    d.line = s.line;
    d.scene = Some(s.id.clone());
    d.episode = Some(s.episode.clone());
    d
}
/// Cut at a scene in story time and at its corresponding presentation boundary for viewers.
pub fn replay(p: &Production, cut: Option<(&SceneId, bool)>) -> ResultOf<State> {
    replay_observed(p, cut, None)
}
pub(crate) fn replay_observed(
    p: &Production,
    cut: Option<(&SceneId, bool)>,
    mut log: Option<&mut Recorder>,
) -> ResultOf<State> {
    unique(p.scenes.iter().flat_map(|s| s.events.iter().map(|e| &e.id)))?;
    let mut state = State::initial(p)?;
    if let Some(log) = &mut log {
        log.start_state(&state)
    }
    let mut order: Vec<_> = p.scenes.iter().enumerate().collect();
    order.sort_by_key(|(_, s)| s.at);
    unique(order.iter().map(|(_, s)| &s.at))?;
    let boundary = if let Some((id, after)) = cut {
        Some((
            p.scenes
                .iter()
                .position(|s| s.id == *id)
                .ok_or_else(|| missing(id))?,
            after,
        ))
    } else {
        None
    };
    for (i, s) in order {
        if let Some((i, after)) = boundary
            && (s.at > p.scenes[i].at || (!after && s.at == p.scenes[i].at))
        {
            break;
        }
        let origin = Some((s, i));
        if let Some(l) = &mut log {
            l.push(Phase::Story, origin, Step::Entered, None)
        }
        for id in &s.cast {
            let present = state.people.get(id).ok_or_else(|| missing(id))?.location == s.location;
            if let Some(l) = &mut log {
                l.push(
                    Phase::Story,
                    origin,
                    Step::Check {
                        condition: Condition::At {
                            who: id.clone(),
                            location: s.location.clone(),
                        },
                        stage: "cast".into(),
                        passed: present,
                    },
                    None,
                )
            }
            if !present {
                return Err(context(
                    error("E0101", format!("{id} is not at {}", s.location)),
                    s,
                ));
            }
        }
        for c in &s.requires {
            if !matches!(c, Condition::Audience { .. }) {
                evaluate(&state, c, "requires", origin, &mut log).map_err(|d| context(d, s))?
            }
        }
        for e in &s.events {
            let result = if let Some(w) = e.action.actor()
                && !s.cast.contains(w)
            {
                Err(error("E0100", format!("{w} is absent")))
            } else if let Action::Move { location, .. } = &e.action
                && !p.locations.contains(location)
            {
                Err(missing(location))
            } else {
                state.apply(e)
            };
            if let Some(l) = &mut log {
                l.push(
                    Phase::Story,
                    origin,
                    Step::Event {
                        event: e.clone(),
                        applied: result.is_ok(),
                    },
                    Some(&state),
                )
            }
            result.map_err(|mut d| {
                d.event = Some(e.id.clone());
                context(d, s)
            })?;
        }
        check_outcomes(&state, s, i, false, &mut log)?;
        if let Some(l) = &mut log {
            l.push(Phase::Story, origin, Step::Completed, None)
        }
    }
    state.audience.clear();
    for (i, s) in p
        .scenes
        .iter()
        .take(boundary.map_or(p.scenes.len(), |(i, after)| i + usize::from(after)))
        .enumerate()
    {
        let origin = Some((s, i));
        if let Some(l) = &mut log {
            l.push(Phase::Presentation, origin, Step::Entered, None)
        }
        for c in &s.requires {
            if matches!(c, Condition::Audience { .. }) {
                evaluate(&state, c, "requires", origin, &mut log).map_err(|d| context(d, s))?
            }
        }
        for e in &s.events {
            if let Action::Reveal { fact } = &e.action {
                state.audience.insert(fact.clone());
                if let Some(l) = &mut log {
                    l.push(
                        Phase::Presentation,
                        origin,
                        Step::Reveal {
                            event: e.id.clone(),
                            fact: fact.clone(),
                        },
                        Some(&state),
                    )
                }
            }
        }
        check_outcomes(&state, s, i, true, &mut log)?;
        if let Some(l) = &mut log {
            l.push(Phase::Presentation, origin, Step::Completed, None)
        }
    }
    if cut.is_none() {
        for c in &p.outcomes {
            evaluate(&state, c, "outcome", None, &mut log).map_err(|mut d| {
                d.code = "E0303";
                d
            })?
        }
    }
    Ok(state)
}

fn evaluate(
    state: &State,
    c: &Condition,
    stage: &str,
    origin: Option<(&Scene, usize)>,
    log: &mut Option<&mut Recorder>,
) -> ResultOf<()> {
    let result = state.check(c);
    if let Some(l) = log {
        let phase = if origin.is_none() {
            Phase::Compilation
        } else if matches!(c, Condition::Audience { .. }) {
            Phase::Presentation
        } else {
            Phase::Story
        };
        l.push(
            phase,
            origin,
            Step::Check {
                condition: c.clone(),
                stage: stage.into(),
                passed: result.is_ok(),
            },
            None,
        )
    }
    result
}
fn check_outcomes(
    state: &State,
    s: &Scene,
    i: usize,
    audience: bool,
    log: &mut Option<&mut Recorder>,
) -> ResultOf<()> {
    for c in &s.ensures {
        if matches!(c, Condition::Audience { .. }) == audience {
            evaluate(state, c, "ensures", Some((s, i)), log).map_err(|mut d| {
                d.code = "E0303";
                context(d, s)
            })?
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exception_is_local() {
        let mut p = parse(include_str!("../tests/order.toml")).unwrap();
        p.scenes[0].events.pop();
        let mut state = State::initial(&p).unwrap();
        let original = state.clone();
        let mut event = p.scenes[0].events[0].clone();
        for reason in ["", "   ", "dream"] {
            if let Action::Require { exception, .. } = &mut event.action {
                *exception = Some(reason.into())
            }
            assert_eq!(state.apply(&event).is_ok(), reason == "dream");
            assert_eq!(state, original);
        }
        assert_eq!(
            state.apply(&p.scenes[0].events[0]).unwrap_err().code,
            "E0200"
        );
    }
    #[test]
    fn ids_are_portable() {
        for raw in ["", "../file", "a/b", "a b", "a.b", "é"] {
            assert!(LocationId::try_from(raw.to_string()).is_err())
        }
        assert!(CharacterId::try_from("jr-10".to_string()).is_ok())
    }
}
