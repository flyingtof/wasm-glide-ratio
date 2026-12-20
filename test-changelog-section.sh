#!/bin/sh
# Tests changelog-section.sh against a fixture CHANGELOG.
set -u
cd "$(dirname "$0")"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
log="$tmp/CHANGELOG.md"
cat > "$log" <<'EOF'
# Changelog

## [0.1.10] - 2026-12-22

### Fixed
- Ten.

## [0.1.2] - 2026-12-21

### Added

## [0.1.1] - 2026-12-21


## [0.1.0] - 2026-12-19

### Added
- First.

[0.1.10]: https://example.com/v0.1.10
[0.1.0]: https://example.com/v0.1.0
EOF

fail=0
check() { # name expected_status expected_stdout actual_status actual_stdout
  if [ "$2" != "$4" ] || [ "$3" != "$5" ]; then
    echo "FAIL: $1 (status $4, output: $5)"
    fail=1
  fi
}

out=$(./changelog-section.sh 0.1.10 "$log"); st=$?
check "0.1.10 prints its section" 0 "### Fixed
- Ten." "$st" "$out"

out=$(./changelog-section.sh 0.1.1 "$log" 2>/dev/null); st=$?
check "0.1.1 empty section fails" 1 "" "$st" "$out"

out=$(./changelog-section.sh 0.1.2 "$log" 2>/dev/null); st=$?
check "0.1.2 headings only fails" 1 "" "$st" "$out"

out=$(./changelog-section.sh 0.1.0 "$log"); st=$?
check "0.1.0 last section, link references excluded" 0 "### Added
- First." "$st" "$out"

err=$(./changelog-section.sh 0.2.0 "$log" 2>&1 >/dev/null); st=$?
case $err in *"no release notes for 0.2.0"*) msg=ok ;; *) msg="$err" ;; esac
check "0.2.0 missing section fails with message" 1 ok "$st" "$msg"

out=$(./changelog-section.sh 0x1y0 "$log" 2>/dev/null); st=$?
check "dots are literal" 1 "" "$st" "$out"

out=$(./changelog-section.sh 0.1.0 "$tmp/missing.md" 2>/dev/null); st=$?
check "missing file fails" 1 "" "$st" "$out"

[ "$fail" = 0 ] && echo OK
exit "$fail"
