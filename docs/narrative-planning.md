# Experimental planner

Use the synthetic planner test from the repository root.

    make build
    dir=$(mktemp -d)
    cp crates/showrunner/tests/model.toml "$dir/Series.toml"
    target/debug/showrunner -C "$dir" explain apply
    target/debug/showrunner -C "$dir" plan --alternatives 2
    target/debug/showrunner -C "$dir" plan --budget 1

The apply step requires the ready flag. Two different steps can enable it. A budget of one stops the search with E0602.

[planning] requires max_scenes, budget, goals and storylets. Optional forbidden lists conditions that must each remain false. Each [[planning.storylets]] declares a unique id, location, cast, seconds, text, effects and optional requires and tags. Effects are ordered events from the move, establish, learn, reveal, open, close and forget subset. Each component can run once. Seconds and tags describe a plan and do not weight the search.

Breadth-first search orders candidates by ID. Fewer scenes win. Each attempted unused candidate costs one unit even when blocked. Already queued paths may still satisfy the goal after the last attempt. States are reconstructed along compact paths. Forbidden checks apply at entry and after every effect. Search stops extending a satisfied path. Depth is capped at 16, storylets at 64, candidate attempts at 100000 and requested alternatives at 32.

An invalid configuration fails validation. E0601 means no solution inside the bounded model. E0602 leaves the question open. With partial success, exhausted signals that alternatives may be incomplete. Exponential branching is the reason for explicit limits. The engine proposes a continuation. Paste, edit and annotate any desired scenes before they become authored material.
