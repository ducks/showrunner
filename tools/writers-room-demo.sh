#!/bin/sh
set -eu
sr=$1
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cp -R fixtures/room "$dir/project"
room() { "$sr" -C "$dir/project" "$@"; }
room develop validate
room develop status
for id in spec cook guest; do room develop show "$id"; done
room develop outline teaser
room context counter > "$dir/context.md"
grep '^## ' "$dir/context.md"
room develop screenplay counter > "$dir/draft"
room develop list --kind note --target counter
room develop preview quiet
cmp "$dir/draft" fixtures/room/development/counter.fountain
room check --strict
room produce -o "$dir/a"
"$sr" verify "$dir/a"
"$sr" reproduce "$dir/a" -o "$dir/repeat"
"$sr" diff "$dir/a" "$dir/repeat" --exit-code
cmp "$dir/project/development/counter.fountain" "$dir/draft"
