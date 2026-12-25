use showrunner::*;
use std::{hint::black_box, time::Instant};
fn measure<T>(name: &str, n: u32, mut f: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..n {
        black_box(f());
    }
    println!("{name:24} {n:8}  {:?}", start.elapsed() / n);
}
fn main() {
    let src = include_str!("../tests/model.toml");
    let p = parse(src).unwrap();
    let c = compile(p.clone()).unwrap();
    assert_eq!(c.production.scenes.len(), 2);
    measure("parse", 300, || parse(black_box(src)).unwrap());
    measure("resolve", 3000, || resolve(black_box(&p)).unwrap());
    measure("dependencies", 3000, || {
        analysis::dependencies(black_box(&p)).unwrap()
    });
    measure("replay + continuity", 2000, || {
        replay(black_box(&p), None).unwrap()
    });
    measure("compile incl clone", 1000, || {
        compile(black_box(p.clone())).unwrap()
    });
    let query = Condition::Knows {
        who: CharacterId("x".into()),
        fact: FactId("flag".into()),
    };
    measure("knowledge", 100000, || {
        c.state.check(black_box(&query)).unwrap()
    });
    measure("timeline", 500, || analysis::timeline(black_box(&p), None));
    measure("Fountain", 10000, || {
        render::fountain(black_box(&p), &p.scenes[0].episode)
    });
    measure("serialize", 1000, || json(black_box(&c)));
    let q = &c;
    measure("plan", 1000, || {
        q.production
            .planning
            .as_ref()
            .unwrap()
            .search(black_box(q), 2)
            .unwrap()
    });
    let mut big = parse(include_str!("../tests/order.toml")).unwrap();
    let mut template = big.scenes.pop().unwrap();
    template.events = (0..100)
        .map(|i| Event {
            id: EventId(i.to_string()),
            action: Action::Activate {
                who: template.cast[0].clone(),
                goal: i.to_string(),
            },
        })
        .collect();
    for i in 0..100 {
        let mut scene = template.clone();
        scene.id = SceneId(i.to_string());
        scene.at = i;
        scene.episode = EpisodeId(i.to_string());
        for e in &mut scene.events {
            e.id.0 = format!("{i}-{}", e.id)
        }
        big.scenes.push(scene)
    }
    assert_eq!(
        replay(&big, None)
            .unwrap()
            .people
            .values()
            .next()
            .unwrap()
            .goals
            .len(),
        100
    );
    measure("replay 10000 events", 30, || {
        replay(black_box(&big), None).unwrap()
    });
}
