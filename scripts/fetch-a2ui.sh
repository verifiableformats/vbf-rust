#!/bin/sh
# Downloads the A2UI 1.0 JSON Schemas the tests check every drawn surface against.
# They come from the npm package @a2ui/web_core and are kept in target/, never in the repository.
# Usage: scripts/fetch-a2ui.sh
set -eu
version="0.17.0"
root="$(cd "$(dirname "$0")/.." && pwd)"
dest="$root/target/a2ui"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
(cd "$work" && npm pack --silent "@a2ui/web_core@$version" > /dev/null)
tar -xzf "$work/a2ui-web_core-$version.tgz" -C "$work"
rm -rf "$dest"
mkdir -p "$dest"
cp -R "$work/package/src/v1_0/schemas/." "$dest/"
echo "A2UI schemas from @a2ui/web_core $version are in target/a2ui"
