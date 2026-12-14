#!/usr/bin/env bash
set -euo pipefail

# Use decimal GB, which also leaves room below GitHub's 2 GiB asset limit.
limit=2000000000
if (( $# == 0 )); then
  echo "Pass the release package paths to check" >&2
  exit 1
fi
failed=0
for package in "$@"; do
  if [[ ! -f "$package" || ! -s "$package" ]]; then
    echo "Missing or empty package: $package" >&2
    failed=1
    continue
  fi
  size="$(stat -c %s "$package")"
  printf '%s: %s bytes (limit: less than %s)\n' "$package" "$size" "$limit"
  if (( size >= limit )); then
    echo "Package exceeds the single-download budget; reduce its size before publishing: $package" >&2
    failed=1
  fi
done
exit "$failed"
