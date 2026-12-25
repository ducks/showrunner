//! Bounded, single-use storylets. No plan mutates the authored production.
use super::*;
use std::collections::VecDeque;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Problem {
    pub max_scenes: usize,
    pub budget: usize,
    pub goals: Vec<Condition>,
    #[serde(default)]
    pub forbidden: Vec<Condition>,
    pub storylets: Vec<Storylet>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Storylet {
    pub id: SceneId,
    pub cast: Vec<CharacterId>,
    pub location: LocationId,
    pub seconds: u32,
    pub text: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub requires: Vec<Condition>,
    pub effects: Vec<Event>,
}
#[derive(Debug, Serialize)]
pub struct Plan {
    pub ids: Vec<SceneId>,
    pub seconds: u64,
    pub fountain: String,
}
#[derive(Debug, Serialize)]
pub struct Search {
    pub plans: Vec<Plan>,
    pub attempts: usize,
    pub exhausted: bool,
}
fn invalid(reason: impl ToString) -> Box<Diagnostic> {
    error("E0600", reason)
}
impl Problem {
    pub fn validate(&self, p: &Production) -> ResultOf<()> {
        if self.goals.is_empty()
            || self.storylets.len() > 64
            || self.max_scenes > 16
            || self.budget > 100_000
        {
            return Err(invalid(
                "Require a goal, at most 64 storylets, depth 16 and budget 100000",
            ));
        }
        unique(self.storylets.iter().map(|s| &s.id))?;
        unique(
            self.storylets
                .iter()
                .flat_map(|s| s.effects.iter().map(|e| &e.id))
                .chain(p.scenes.iter().flat_map(|s| s.events.iter().map(|e| &e.id))),
        )?;
        let known = |w: &CharacterId| p.characters.iter().any(|c| c.id == *w);
        for c in self
            .goals
            .iter()
            .chain(&self.forbidden)
            .chain(self.storylets.iter().flat_map(|s| &s.requires))
        {
            let valid = match c {
                Condition::True { fact } | Condition::Audience { fact } => {
                    p.facts.contains_key(fact)
                }
                Condition::Knows { who, fact } => known(who) && p.facts.contains_key(fact),
                Condition::At { who, location } => known(who) && p.locations.contains(location),
                Condition::Open { .. } => true,
            };
            if !valid {
                return Err(invalid(format!("Invalid condition {c:?}")));
            }
        }
        for s in &self.storylets {
            unique(s.cast.iter())?;
            if !p.locations.contains(&s.location) || !s.cast.iter().all(known) {
                return Err(invalid(format!("Check cast or location of {}", s.id)));
            }
            for e in &s.effects {
                let supported = match &e.action {
                    Action::Move { location, .. } => p.locations.contains(location),
                    Action::Establish { .. }
                    | Action::Learn { .. }
                    | Action::Reveal { .. }
                    | Action::Open { .. }
                    | Action::Close { .. }
                    | Action::Forget { .. } => true,
                    _ => false,
                };
                if !supported
                    || e.action.actor().is_some_and(|w| !s.cast.contains(w))
                    || e.action.fact().is_some_and(|f| !p.facts.contains_key(f))
                {
                    return Err(invalid(format!("Invalid or unsupported effect {}", e.id)));
                }
            }
        }
        Ok(())
    }
    fn forbidden(&self, state: &State) -> bool {
        self.forbidden.iter().any(|c| state.check(c).is_ok())
    }
    pub fn step(&self, state: &State, s: &Storylet) -> ResultOf<State> {
        for w in &s.cast {
            state.check(&Condition::At {
                who: w.clone(),
                location: s.location.clone(),
            })?
        }
        for c in &s.requires {
            state.check(c)?
        }
        let mut next = state.clone();
        for e in &s.effects {
            next.apply(e)?;
            if self.forbidden(&next) {
                return Err(invalid("Would enter a forbidden state"));
            }
        }
        Ok(next)
    }
    pub fn search(&self, c: &Compiled, limit: usize) -> ResultOf<Search> {
        self.validate(&c.production)?;
        if !(1..=32).contains(&limit) {
            return Err(invalid("Choose 1 to 32 alternatives"));
        }
        let mut result = Search {
            plans: vec![],
            attempts: 0,
            exhausted: false,
        };
        if self.forbidden(&c.state) {
            return Err(error("E0601", "Initial state is forbidden"));
        }
        let mut choices: Vec<_> = self.storylets.iter().collect();
        choices.sort_by_key(|s| &s.id);
        // Queue compact paths. Recompute at most max_scenes steps per expansion.
        let mut queue: VecDeque<Vec<&Storylet>> = VecDeque::from([vec![]]);
        while let Some(path) = queue.pop_front() {
            let mut state = c.state.clone();
            for s in &path {
                state = self.step(&state, s)?
            }
            if self.goals.iter().all(|g| state.check(g).is_ok()) {
                result.plans.push(Plan {
                    ids: path.iter().map(|s| s.id.clone()).collect(),
                    seconds: path.iter().map(|s| u64::from(s.seconds)).sum(),
                    fountain: path
                        .iter()
                        .map(|s| s.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n\n"),
                });
                if result.plans.len() == limit {
                    break;
                }
                continue;
            }
            if path.len() == self.max_scenes {
                continue;
            }
            for s in &choices {
                if path.iter().any(|used| used.id == s.id) {
                    continue;
                }
                if result.attempts == self.budget {
                    result.exhausted = true;
                    continue;
                }
                result.attempts += 1;
                if self.step(&state, s).is_ok() {
                    let mut next = path.clone();
                    next.push(s);
                    queue.push_back(next)
                }
            }
        }
        if result.plans.is_empty() {
            return Err(if result.exhausted {
                error("E0602", "Search budget exhausted. Increase budget.")
            } else {
                error("E0601", "No solution within the scene limit.")
            });
        }
        Ok(result)
    }
}
