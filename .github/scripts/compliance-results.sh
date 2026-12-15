#!/bin/sh
# Turns the results of CI's jobs into crumbkit's results file, a
# trew/results/v1 document on standard output. CI's `results` job runs it
# with each job's result, as GitHub Actions reports it in `needs`:
#
#   sh .github/scripts/compliance-results.sh lane=success crumbkit=success profiles=success macos=success
#
# Each job is the case `gates/<job>` of standards.toml's suite `gates`.
# `success` is `pass`, `failure` is `fail`, and `cancelled` and `skipped`
# are `not_run` with the code `crumbkit::gates::<result>`.
# The script refuses an unknown job, an unknown result, and a job that is
# missing or given twice: it exits with 2, says why on standard error and
# prints nothing on standard output. Every string it prints is fixed, so it
# needs no JSON escaping.
set -eu

# The jobs that are the cases of the suite `gates`, in the order printed.
jobs="lane crumbkit profiles macos"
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
    success | failure | cancelled | skipped) ;;
    *) refuse "the job '$job' has the result '$result'; a result is success, failure, cancelled or skipped" ;;
  esac
  given="$given$job "
  results="$results$job=$result "
done

entries=""
for job in $jobs; do
  case "$given" in
    *" $job "*) ;;
    *) refuse "the job '$job' has no result; give $job=<result>" ;;
  esac
  result="${results#* "$job"=}"
  result="${result%% *}"
  case "$result" in
    success) entry="{\"id\": \"gates/$job\", \"result\": \"pass\"}" ;;
    failure) entry="{\"id\": \"gates/$job\", \"result\": \"fail\", \"output\": \"the $job job failed; its log in this workflow run says why\"}" ;;
    *) entry="{\"id\": \"gates/$job\", \"result\": \"not_run\", \"code\": \"$code::gates::$result\", \"message\": \"The $job job was $result, so this run did not judge it.\"}" ;;
  esac
  entries="$entries${entries:+,
}    $entry"
done

printf '{\n  "schema": "trew/results/v1",\n  "rules": [\n%s\n  ]\n}\n' "$entries"
