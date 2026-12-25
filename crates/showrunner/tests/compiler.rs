use showrunner::*;
const SHORT: &str = include_str!("slots.toml");
#[test]
fn scene() {
    let c = compile(parse(SHORT).unwrap()).unwrap();
    let f = render::artifacts(&c);
    assert!(f["short.fountain"].contains(" E"));
    assert!(f["production.json"].contains("Slots"));
}
#[test]
fn invalid() {
    for (from, to, code) in [
        ("schema = 1", "schema = 9", "E0005"),
        ("cast = [\"x\"]", "cast = [\"mo\"]", "E0001"),
        ("locations = [\"a\"]", "locations = []", "E0002"),
        ("id = \"x\"", "id = \"../x\"", "E0005"),
    ] {
        assert_eq!(
            parse(&SHORT.replace(from, to))
                .and_then(compile)
                .unwrap_err()
                .code,
            code
        );
    }
}
pub const BROKEN: &str = include_str!("order.toml");
#[test]
fn order_matters() {
    let mut p = parse(BROKEN).unwrap();
    let d = compile(p.clone()).unwrap_err();
    assert_eq!((d.code, d.line), ("E0200", 11));
    p.scenes[0].events.swap(0, 1);
    let c = compile(p).unwrap();
    let id = &c.production.scenes[0].id;
    let before = replay(&c.production, Some((id, false))).unwrap();
    assert_ne!(before, c.state);
    assert_eq!(replay(&c.production, Some((id, true))).unwrap(), c.state);
}
#[test]
fn claims() {
    for stance in ["guess", "lie", "ambiguous"] {
        let mut p = parse(
            &BROKEN
                .replace(
                    "kind = \"require\"",
                    &format!("kind = \"claim\", stance = \"{stance}\""),
                )
                .replace("flag = true", "flag = false"),
        )
        .unwrap();
        p.scenes[0].events.pop();
        assert_eq!(State::initial(&p).unwrap(), compile(p).unwrap().state)
    }
}
#[test]
fn ownership_is_atomic() {
    let p = parse(SHORT).unwrap();
    let mut st = State::initial(&p).unwrap();
    let old = st.clone();
    let x = p.characters[0].id.clone();
    assert_eq!(
        st.apply(&Event {
            id: EventId("give".into()),
            action: Action::Transfer {
                who: x.clone(),
                to: x,
                object: ObjectId("key".into())
            }
        })
        .unwrap_err()
        .code,
        "E0102"
    );
    assert_eq!(old, st)
}
#[test]
fn planning() {
    let c = compile(parse(include_str!("model.toml")).unwrap()).unwrap();
    let mut p = c.production.planning.clone().unwrap();
    assert_eq!(
        p.step(
            &c.state,
            p.storylets.iter().find(|s| s.id.0 == "apply").unwrap()
        )
        .unwrap_err()
        .code,
        "E0202"
    );
    let r = p.search(&c, 2).unwrap();
    assert_eq!(r.plans.len(), 2);
    assert_eq!(r.plans[0].ids[0].0, "enable");
    p.storylets.reverse();
    assert_eq!(json(&r), json(&p.search(&c, 2).unwrap()));
    p.budget = 1;
    assert_eq!(p.search(&c, 1).unwrap_err().code, "E0602");
    p.budget = 20;
    p.max_scenes = 1;
    assert_eq!(p.search(&c, 1).unwrap_err().code, "E0601");
    p.max_scenes = 2;
    p.forbidden.push(Condition::True {
        fact: FactId("ready".into()),
    });
    assert_eq!(p.search(&c, 1).unwrap_err().code, "E0601");
    p.goals.clear();
    assert_eq!(p.search(&c, 1).unwrap_err().code, "E0600");
}
