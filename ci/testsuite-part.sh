#!/usr/bin/env bash
# Runs one part of Cargo's test suite: testsuite-part.sh <part, from 0> <number of parts>
set -euo pipefail

part=$1
parts=$2
suite=(cargo test --locked -p cargo --test testsuite)

"${suite[@]}" --no-run
list=$(mktemp)
"${suite[@]}" -- --list --format terse > "$list"
names=()
while IFS= read -r name; do
    names+=("$name")
done < <(sed -n 's/: test$//p' "$list" | sort | awk -v part="$part" -v parts="$parts" 'NR % parts == part')
echo "${#names[@]} of $(grep -c ': test$' "$list") tests"
# With an empty list, no test would run or all of them.
[ "${#names[@]}" -gt 1000 ]
"${suite[@]}" --no-fail-fast -- --exact "${names[@]}"
