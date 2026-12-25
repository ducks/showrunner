# Dialogue and generation locks

Keep ordinary lines in Fountain. Put {{slot}} in the body and define [scenes.variants.slot] with who and an ordered choices list. Set pin = 0 for the first line. Each declared marker must occur exactly once. A replacement cannot contain another marker.

The version 1 draw hashes the UTF-8 slash-separated fields dialogue-v1, decimal seed, episode ID, scene ID, character ID and slot ID. Interpret the first eight BLAKE3 bytes as little-endian u64 and take the remainder by choice count. Tiny modulo bias is acceptable for editorial alternatives. This is one draw per slot. Changing the cast elsewhere consumes no stream.

## Local approval

1. Leave proposed text in candidates/. It is never scanned. Review provenance and edits in Git.
2. Copy only accepted text to approved/ and reference it with approved = "approved/last.txt" in place of choices and pin. A final newline becomes part of the line replacement. Manual prose needs no slot.
3. Run showrunner lock. Review the JSON diff of Series.lock alongside the approved file. Commit both. Each selection stores an input digest over the versioned key, scene template, variant settings and speaker definition. An output digest, optional choice index and approval path identify the exact replacement.
4. Run showrunner build --offline --locked. Missing or changed selections fail before output. For a prefix, verification considers slots in retained scenes. Normal builds also stay offline. Lock writes are explicit. No build regenerates an approved line.

## Future provider boundary

A provider would receive a normalized request containing only authorized facts, speaker state, scene goal, voice constraints, selected line history, prompt and generator versions, model revision, inference parameters and author instructions. Record its digest alongside exact candidate bytes and provider metadata. Rejection keeps a candidate out of compiled input. Human approval should record the reviewer, source request and approved hash separately. Retain exact bytes for replay even when seeds exist. Stale context should request review. Today no provider runs and lock inputs omit live world context because the variant selector never reads it.
