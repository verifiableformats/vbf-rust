#!/bin/sh
# Copies the example and every valid pack example from a checkout of the vbf repository.
# Usage: scripts/sync-examples.sh path/to/vbf
set -eu
source="${1:?give the path to a checkout of the vbf repository}"
root="$(cd "$(dirname "$0")/.." && pwd)"
rm -rf "$root/examples"
mkdir -p "$root/examples"
cp "$source"/examples/*.vbf.json "$root/examples/"
for file in "$source"/packs/*/examples/pass/*.vbf.json; do
    pack="$(basename "$(dirname "$(dirname "$(dirname "$file")")")")"
    cp "$file" "$root/examples/$pack-$(basename "$file")"
done
commit="$(git -C "$source" rev-parse HEAD)"
printf 'These files are copied from https://github.com/verifiableformats/vbf at commit %s.\nRun scripts/sync-examples.sh to copy them again.\n' "$commit" > "$root/examples/SOURCE.md"
