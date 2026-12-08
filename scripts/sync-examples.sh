#!/bin/sh
# Copies the example apps of the vbf repository and the valid examples of its core pack and of each pack in a folder
# of pack checkouts, such as verifiableformats/vbf-pack-app cloned into packs/app.
# Usage: scripts/sync-examples.sh path/to/vbf path/to/packs
set -eu
vbf="${1:?give the path to a checkout of the vbf repository}"
packs="${2:?give the path to a folder of pack checkouts}"
root="$(cd "$(dirname "$0")/.." && pwd)"
rm -rf "$root/examples"
mkdir -p "$root/examples"
cp "$vbf"/examples/*.vbf.json "$root/examples/"
source="$root/examples/SOURCE.md"
printf 'These files are copied from these repositories, at these commits:\n\n' > "$source"
for dir in "$vbf/packs/core" "$packs"/*; do
    [ -f "$dir/pack.json" ] || continue
    pack="$(basename "$dir")"
    for file in "$dir"/examples/pass/*.vbf.json; do
        cp "$file" "$root/examples/$pack-$(basename "$file")"
    done
    remote="$(git -C "$dir" remote get-url origin)"
    printf -- '- %s at %s\n' "${remote%.git}" "$(git -C "$dir" rev-parse HEAD)" >> "$source"
done
printf '\nRun `scripts/sync-examples.sh path/to/vbf path/to/packs` to copy them again.\n' >> "$source"
