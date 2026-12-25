# 001 · Immutable execution records

An editable project answers what a writer intends today. An experiment needs the files, observations and compiler identity from the moment it ran. Replacing dist loses that evidence. Comparing only screenplays misses changes in knowledge, beliefs and audience information.

Keep Production as the existing authoring IR and introduce record::Record as an opt-in snapshot. Store the real renderer output and observe the existing two-pass reducer. Capture state deltas so future readers can inspect old decisions without reimplementing historical logic. Align scenes and events by stable IDs. Preserve failed attempts when source acquisition succeeds.

Use an ordinary directory with an exclusive reservation and a manifest published last. Integrity covers the payloads without a self-hash. Costs include in-memory snapshots, extra state comparison work during capture and an explicit schema compatibility boundary. An archive contains data. It never instructs Showrunner to execute a historical binary.
