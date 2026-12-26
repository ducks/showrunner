//! Shared skill references bundled at compile time.
pub const WORKFLOWS: &[(&str, &str, &str)] = &[
    (
        "develop_series",
        "Series specification",
        include_str!("../../../../skills/showrunner/references/develop_series.md"),
    ),
    (
        "develop_character",
        "Character development",
        include_str!("../../../../skills/showrunner/references/develop_character.md"),
    ),
    (
        "develop_relationship",
        "Two views of a relationship",
        include_str!("../../../../skills/showrunner/references/develop_relationship.md"),
    ),
    (
        "break_episode",
        "Break an episode",
        include_str!("../../../../skills/showrunner/references/break_episode.md"),
    ),
    (
        "outline_episode",
        "Scene outline",
        include_str!("../../../../skills/showrunner/references/outline_episode.md"),
    ),
    (
        "write_scene",
        "Fountain scene",
        include_str!("../../../../skills/showrunner/references/write_scene.md"),
    ),
    (
        "story_pass",
        "Story review",
        include_str!("../../../../skills/showrunner/references/story_pass.md"),
    ),
    (
        "character_pass",
        "Character review",
        include_str!("../../../../skills/showrunner/references/character_pass.md"),
    ),
    (
        "dialogue_pass",
        "Dialogue review",
        include_str!("../../../../skills/showrunner/references/dialogue_pass.md"),
    ),
    (
        "comedy_pass",
        "Comedy review",
        include_str!("../../../../skills/showrunner/references/comedy_pass.md"),
    ),
    (
        "continuity_pass",
        "Continuity review",
        include_str!("../../../../skills/showrunner/references/continuity_pass.md"),
    ),
    (
        "accessibility_pass",
        "Comprehension review",
        include_str!("../../../../skills/showrunner/references/accessibility_pass.md"),
    ),
    (
        "table_read",
        "Text table read",
        include_str!("../../../../skills/showrunner/references/table_read.md"),
    ),
    (
        "production_review",
        "Production retrospective",
        include_str!("../../../../skills/showrunner/references/production_review.md"),
    ),
    (
        "compare_timelines",
        "Timeline comparison",
        include_str!("../../../../skills/showrunner/references/compare_timelines.md"),
    ),
];
pub fn find(name: &str) -> Option<&'static str> {
    WORKFLOWS.iter().find(|w| w.0 == name).map(|w| w.2)
}
