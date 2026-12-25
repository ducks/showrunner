use proptest::prelude::*;
use showrunner::*;

fn example() -> Production {
    parse(include_str!("slots.toml")).unwrap()
}
#[test]
fn locality() {
    let mut p = example();
    let a = compile(p.clone()).unwrap();
    let mut other = parse(include_str!("../src/starter.toml"))
        .unwrap()
        .scenes
        .remove(0);
    other.id = SceneId("other".into());
    other.at = 10;
    other.location = LocationId("a".into());
    p.scenes.insert(0, other);
    let b = compile(p.clone()).unwrap();
    assert_eq!(json(&a.selections), json(&b.selections));
    assert_eq!(a.production.scenes[0].text, b.production.scenes[1].text);
    assert!((0..30).any(|seed| {
        p.seed = seed;
        let c = compile(p.clone()).unwrap();
        assert_eq!(c.production.scenes[0].text, b.production.scenes[0].text);
        assert!(c.production.scenes[1].text.contains(" E"));
        c.production.scenes[1].text != b.production.scenes[1].text
    }));
    p.scenes[1]
        .variants
        .get_mut(&VariantId("slot".into()))
        .unwrap()
        .pin = Some(2);
    assert!(
        compile(p).unwrap().production.scenes[1]
            .text
            .contains("C E")
    );
}
proptest! {
 #[test]fn trust_is_atomic(deltas in prop::collection::vec(-120i16..120,1..30)){
 let mut p=example();let who=p.characters[0].id.clone();let target=CharacterId("lee".into());
 let mut c=p.characters[0].clone();c.id=target.clone();p.characters.push(c);
 p.relationships.push(Relationship{source:who.clone(),target:target.clone(),trust:50});
 let mut st=State::initial(&p).unwrap();let mut accepted=vec![];
 for (i,delta) in deltas.into_iter().enumerate(){
 let old=st.clone();let event=Event{id:EventId(i.to_string()),action:Action::Trust{who:who.clone(),target:target.clone(),delta}};
 let next=old.relationships[0].trust+delta;
 let ok=st.apply(&event).is_ok();prop_assert_eq!(ok,(0..=100).contains(&next));
 if ok{prop_assert_eq!(st.relationships[0].trust,next);accepted.push(event)}else{prop_assert_eq!(&st,&old)}
 }
 let mut copy=State::initial(&p).unwrap();let split=accepted.len()/2;
 for e in &accepted[..split]{copy.apply(e).unwrap()}
 let mut snapshot=copy.clone();for e in &accepted[split..]{snapshot.apply(e).unwrap()}
 prop_assert_eq!(snapshot,st);
 }
 #[test]fn stable_identity(seed in 0..10000u64){
 let mut p=example();p.seed=seed;
 let id=&p.scenes[0].id;
 let decoded:SceneId=serde_json::from_str(&json(id)).unwrap();prop_assert_eq!(id,&decoded);
 let a=render::artifacts(&compile(p.clone()).unwrap());
 let b=render::artifacts(&compile(p).unwrap());prop_assert_eq!(a,b);
 }
}
#[test]
fn unordered_data() {
    let mut p = parse(include_str!("model.toml")).unwrap();
    let a = render::artifacts(&compile(p.clone()).unwrap());
    p.characters.reverse();
    p.relationships.reverse();
    p.locations.reverse();
    for s in &mut p.scenes {
        s.cast.reverse();
        s.depends.reverse()
    }
    assert_eq!(a, render::artifacts(&compile(p).unwrap()));
}

proptest! {
 #[test]
 fn chain_impact_is_transitive(n in 2usize..40){
 let mut p=example();
 let template=p.scenes.remove(0);
 for i in 0..n {
 let mut s=template.clone();
 s.id=SceneId(format!("s{i}"));s.at=i as u64;
 if i>0{s.depends.push(p.scenes[i-1].id.clone())}
 p.scenes.push(s);
 }
 analysis::dependencies(&p).unwrap();
 prop_assert_eq!(analysis::impact(&p,&p.scenes[0].id),p.scenes.iter().skip(1).map(|s|s.id.clone()).collect::<Vec<_>>());
 let last=p.scenes[n-1].id.clone();p.scenes[0].depends.push(last);
 prop_assert_eq!(analysis::dependencies(&p).unwrap_err().code,"E0302");
 }
}
