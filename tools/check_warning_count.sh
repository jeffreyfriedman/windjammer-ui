#!/bin/sh
# Usage: check_warning_count.sh "<last line of wj check output>" <baseline-file>
# Passes only when the summary parses to an integer equal to the baseline. An unparsable
# summary (or baseline) fails: a non-integer count must never make both comparisons false.
summary=$1
baseline_file=$2
count=$(printf '%s\n' "$summary" | sed -nE 's/.* ([0-9]+) warning\(s\).*/\1/p')
baseline=$(tr -d '[:space:]' < "$baseline_file")
case $count in ''|*[!0-9]*) echo "cannot parse a warning count from: $summary" >&2; exit 2;; esac
case $baseline in ''|*[!0-9]*) echo "baseline is not an integer: $baseline" >&2; exit 2;; esac
echo "warnings: $count (baseline $baseline)"
if [ "$count" -gt "$baseline" ]; then
  echo "warning count went up; fix the new warnings" >&2
  exit 1
fi
if [ "$count" -lt "$baseline" ]; then
  echo "warning count went down; lower tools/wj_warnings.baseline to $count in this PR" >&2
  exit 1
fi
