//! A single independent draw per named slot. Approved bytes are never sampled.
use super::*;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub who: CharacterId,
    #[serde(default)]
    pub choices: Vec<String>,
    pub pin: Option<usize>,
    pub approved: Option<String>,
    #[serde(skip)]
    pub content: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Selection {
    pub input: String,
    pub output: String,
    pub index: Option<usize>,
    pub approved: Option<String>,
}
pub type Lock = BTreeMap<SceneId, BTreeMap<VariantId, Selection>>;
fn digest(s: &str) -> String {
    blake3::hash(s.as_bytes()).to_hex().to_string()
}
pub fn expand(p: &mut Production) -> ResultOf<Lock> {
    let mut lock = Lock::new();
    for s in &mut p.scenes {
        let template = s.text.clone();
        for (id, v) in &s.variants {
            let marker = format!("{{{{{id}}}}}");
            let invalid = || {
                context(
                    error(
                        "E0005",
                        format!("Check slot {id}, its speaker, choices and pin"),
                    ),
                    s,
                )
            };
            if !s.cast.contains(&v.who) || template.matches(&marker).count() != 1 {
                return Err(invalid());
            }
            let key = format!(
                "dialogue-v1/{}/{}/{}/{}/{}",
                p.seed, s.episode, s.id, v.who, id
            );
            let (line, index) = if v.approved.is_some() {
                if v.pin.is_some() || !v.choices.is_empty() {
                    return Err(invalid());
                }
                (v.content.as_ref().ok_or_else(invalid)?, None)
            } else {
                if v.choices.is_empty() {
                    return Err(invalid());
                }
                let bytes = blake3::hash(key.as_bytes());
                let draw = u64::from_le_bytes(bytes.as_bytes()[..8].try_into().unwrap());
                let i = v.pin.unwrap_or((draw % v.choices.len() as u64) as usize);
                (v.choices.get(i).ok_or_else(invalid)?, Some(i))
            };
            if line.contains("{{") || line.is_empty() {
                return Err(invalid());
            }
            let input = digest(&json(&(
                &key,
                &template,
                v,
                p.characters.iter().find(|c| c.id == v.who),
            )));
            lock.entry(s.id.clone()).or_default().insert(
                id.clone(),
                Selection {
                    input,
                    output: digest(line),
                    index,
                    approved: v.approved.clone(),
                },
            );
            s.text = s.text.replace(&marker, line);
        }
    }
    Ok(lock)
}
