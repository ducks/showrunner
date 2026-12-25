#!/bin/sh
# Each invocation owns a fresh directory. Leave the archives available for inspection.
set -eu
sr=$1
root=$(mktemp -d)
echo "Demo directory  $root"
cp -R fixtures/harbor "$root/source"
"$sr" -C "$root/source" produce --output "$root/a" --scenario crossing --quiet
sed 's/value="suspect"/value="yes"/' fixtures/harbor/Series.toml > "$root/source/Series.toml"
"$sr" -C "$root/source" produce --output "$root/b" --scenario crossing --quiet
"$sr" diff "$root/a" "$root/b"
if [ "${2:-}" = --diff ]; then exit 0; fi
"$sr" inspect "$root/a"
"$sr" trace "$root/a" --scene meeting --character morgan
"$sr" state "$root/a" --scene meeting --character morgan
"$sr" state "$root/a" --scene meeting --before --audience
"$sr" verify "$root/a"
"$sr" verify "$root/b"
mv "$root/source" "$root/relocated"
"$sr" reproduce "$root/a" --output "$root/repeat"
"$sr" diff "$root/a" "$root/repeat" --exit-code
if "$sr" -C fixtures/failure produce --output "$root/failed"; then
    echo 'Expected E0200' >&2
    exit 1
else
    test "$?" = 1
fi
"$sr" verify "$root/failed"
