#!/bin/sh
# Turns the results of CI's jobs into crumbkit's results file, a
# trew/results/v1 document on standard output. CI's `results` job runs it
# with each job's result, as GitHub Actions reports it in `needs`:
#
#   sh .github/scripts/compliance-results.sh lane=success crumbkit=success features=success profiles=success macos=success
#
# Each job is the case `gates/<job>` of standards.toml's suite `gates`.
# The `lane` job's clippy and tests also check the rules of crumbkit's
# standard in `lane_rules`, so each takes that job's result and is printed
# before the cases. The rules in `unmet_rules` follow them and always fail.
# `success` is `pass`, `failure` is `fail`, and `cancelled`, `skipped` and
# `abandoned` are `not_run` with the code `crumbkit::gates::<result>`.
# GitHub documents only the first four results, but it has passed
# `abandoned` for a job that was cancelled while it ran.
# The script refuses an unknown job, an unknown result, and a job that is
# missing or given twice: it exits with 2, says why on standard error and
# prints nothing on standard output. Every string it prints is fixed, so it
# needs no JSON escaping.
set -eu

# The jobs that are the cases of the suite `gates`, in the order printed.
jobs="lane crumbkit features profiles macos"
# The rules of crumbkit's standard that the `lane` job checks, in the order
# printed. The shared lane runs clippy and the tests on the whole workspace
# with every feature, which run every check that crumbkit-standards.toml
# binds to these rules: cargo-crumbkit's crumbkit-test checks, its schema,
# reference, examples, standards and tool-skill tests, and clippy.toml's
# KIT-DUR-1, KIT-DUR-2 and KIT-PROC-1 entries, with cargo-crumbkit's deadline
# and output-limit tests. KIT-3's review of each new code's area
# happens in the pull request that lists the area in cargo-crumbkit's
# src/tests.rs, whose test fails until each area is listed.
lane_rules="KIT-1 KIT-2 KIT-3 KIT-4 KIT-5 KIT-6 KIT-7 KIT-9 KIT-DUR-1 KIT-DUR-2 KIT-PROC-1 KIT-SKILL-1"
# The rules that crumbkit-standards.toml binds and excepts because
# cargo-crumbkit does not meet them yet, in the order printed. No job checks
# them, so each fails whatever the jobs' results, with a fixed output that
# points at its exception. A rule leaves this list in the change that
# deletes its exception and binds it to a check that a job runs.
unmet_rules="KIT-8 KIT-USE-1 KIT-USE-2"
# The first segment of each not_run code.
code=crumbkit

refuse() {
  echo "compliance-results: $1" >&2
  exit 2
}

# Each given job, and each job with its result, as space-separated words.
given=" "
results=" "
for argument in "$@"; do
  case "$argument" in
    *=*) ;;
    *) refuse "the argument '$argument' is not <job>=<result>" ;;
  esac
  job="${argument%%=*}"
  result="${argument#*=}"
  case "$job" in
    "" | *[!a-z0-9-]*) refuse "the job '$job' is not a case of the suite gates; the cases are: $jobs" ;;
  esac
  case " $jobs " in
    *" $job "*) ;;
    *) refuse "the job '$job' is not a case of the suite gates; the cases are: $jobs" ;;
  esac
  case "$given" in
    *" $job "*) refuse "the job '$job' is given twice" ;;
  esac
  case "$result" in
    success | failure | cancelled | skipped | abandoned) ;;
    *) refuse "the job '$job' has the result '$result'; a result is success, failure, cancelled, skipped or abandoned" ;;
  esac
  given="$given$job "
  results="$results$job=$result "
done

for job in $jobs; do
  case "$given" in
    *" $job "*) ;;
    *) refuse "the job '$job' has no result; give $job=<result>" ;;
  esac
done

# The result the job $1 was given.
result_of() {
  result="${results#* "$1"=}"
  result="${result%% *}"
}

entries=""

# Appends the entry of the rule or case $1 that the job $2 judged with $3.
add() {
  case "$3" in
    success) entry="{\"id\": \"$1\", \"result\": \"pass\"}" ;;
    failure) entry="{\"id\": \"$1\", \"result\": \"fail\", \"output\": \"the $2 job failed; its log in this workflow run says why\"}" ;;
    *) entry="{\"id\": \"$1\", \"result\": \"not_run\", \"code\": \"$code::gates::$3\", \"message\": \"The $2 job was $3, so this run did not judge it.\"}" ;;
  esac
  entries="$entries${entries:+,
}    $entry"
}

result_of lane
for rule in $lane_rules; do
  add "crumbkit/$rule" lane "$result"
done
for rule in $unmet_rules; do
  entries="$entries${entries:+,
}    {\"id\": \"crumbkit/$rule\", \"result\": \"fail\", \"output\": \"cargo-crumbkit does not meet this rule yet; the exception in crumbkit-standards.toml says why and what ends it\"}"
done
for job in $jobs; do
  result_of "$job"
  add "gates/$job" "$job" "$result"
done

printf '{\n  "schema": "trew/results/v1",\n  "rules": [\n%s\n  ]\n}\n' "$entries"
