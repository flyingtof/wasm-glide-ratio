#!/bin/sh
# Prints the release notes of a version: its section of CHANGELOG.md, without
# the heading and the link references. Fails if the section is missing, empty
# or has nothing but category headings.
#   ./changelog-section.sh <version> [file]
set -eu

version=$1
file=${2:-CHANGELOG.md}

notes=""
if [ -f "$file" ]; then
  notes=$(awk -v h="## [$version] " '
    index($0, h) == 1 { inside = 1; next }
    inside && /^## / { exit }
    inside && /^\[[^]]*\]: / { next }
    inside { print }
  ' "$file" | sed -e '/./,$!d')
fi

# Category headings alone (### Added...) are no release notes either.
if [ -z "$(printf '%s\n' "$notes" | grep -v '^###' | tr -d '[:space:]')" ]; then
  echo "error: no release notes for $version in $file" >&2
  exit 1
fi
printf '%s\n' "$notes"
