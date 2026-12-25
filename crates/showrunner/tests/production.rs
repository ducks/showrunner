use showrunner::*;
fn fixture() -> Production {
    parse(include_str!("model.toml")).unwrap()
}
#[test]
fn chronological_replay_and_presentation() {
    let p = fixture();
    let c = compile(p.clone()).unwrap();
    let f = FactId("flag".into());
    let x = CharacterId("x".into());
    let y = CharacterId("y".into());
    assert_eq!(c.state.people[&x].knowledge[&f], Some(EventId("e1".into())));
    assert!(!c.state.people[&y].knowledge.contains_key(&f));
    assert_eq!(c.state.relationships[0].trust, 15);
    assert_eq!(c.state.relationships[1].trust, 30);
    assert_eq!(c.state.objects[&ObjectId("item".into())], y);
    let cut = replay(&p, Some((&p.scenes[1].id, true))).unwrap();
    assert!(cut.audience.contains(&f));
    assert!(!cut.people[&x].knowledge.contains_key(&f));
    assert!(c.warnings.is_empty());
    assert_eq!(analysis::diff(&c, &c), serde_json::json!([]));
    assert_eq!(
        analysis::impact(&p, &p.scenes[0].id),
        vec![p.scenes[1].id.clone()]
    );
}
#[test]
fn guards() {
    for (case, code) in ["E0301", "E0302", "E0101", "E0303", "E0201"]
        .into_iter()
        .enumerate()
    {
        let mut p = fixture();
        match case {
            0 => p.scenes[1].depends.clear(),
            1 => p.scenes[0].depends.push(SceneId("s2".into())),
            2 => p.scenes[1].location = LocationId("b".into()),
            3 => {
                p.scenes[0].events.remove(0);
            }
            _ => {
                p.scenes[0].events.remove(3);
            }
        }
        assert_eq!(compile(p).unwrap_err().code, code)
    }
}
