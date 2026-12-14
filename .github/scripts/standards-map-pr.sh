#!/bin/sh
# Opens the pull request that moves crumbkit's adoption map to the release
# VERSION, after `cargo xtask standards-map` has rewritten crumbkit-standards.toml
# and standards/crumbkit.toml in the working tree. The release workflow's
# standards-map job runs it with these environment variables:
#
#   VERSION     the version that the map moved to, such as 0.6.10
#   REPOSITORY  the repository as <owner>/<name>
#   GH_TOKEN    the release App token, which gh and the push use
#
# The branch is release-bot/standards-map-v<VERSION>, which only this script
# writes. The script opens no pull request when any pull request from that
# branch of REPOSITORY exists, open or closed, so a person who closes the
# bot's pull request does not get a new one. When the branch exists with no
# pull request, the script replaces it only when its tip is a commit of this
# script's author whose parent is on main, which is what a run that failed
# before opening its pull request leaves; otherwise it exits with status 1
# and names the branch, so it never replaces a branch that a person made.
set -eu

branch="release-bot/standards-map-v$VERSION"
title="crumbkit's adoption map takes the $VERSION standards"
author_name='crumbkit-release[bot]'
author_email='341067676+crumbkit-release[bot]@users.noreply.github.com'
owner=${REPOSITORY%%/*}

# The head filter names the owner, so a pull request from a fork whose branch
# has the same name does not count.
count=$(gh api "repos/$REPOSITORY/pulls?head=$owner:$branch&state=all" --jq length)
if [ "$count" -ne 0 ]; then
  echo "A pull request from $branch already exists, open or closed, so this run opens none."
  exit 0
fi

lease=
status=0
git ls-remote --exit-code origin "refs/heads/$branch" >/dev/null || status=$?
case $status in
  0)
    git fetch --quiet origin "+refs/heads/$branch:refs/remotes/origin/$branch"
    tip=$(git rev-parse "refs/remotes/origin/$branch")
    if [ "$(git log -1 --format=%ae "$tip")" != "$author_email" ] ||
      ! git merge-base --is-ancestor "$tip^" origin/main 2>/dev/null; then
      echo "::error::The branch $branch exists with no pull request, and its tip $tip is not a commit of this job on main. A person must delete that branch, or write the pull request that moves crumbkit-standards.toml to $VERSION by hand."
      exit 1
    fi
    lease="--force-with-lease=refs/heads/$branch:$tip"
    ;;
  2) ;;
  *) exit "$status" ;;
esac

body="The release workflow's standards-map job wrote this change after the $VERSION release published. crumbkit-standards.toml names the $VERSION release and its tag commit, and standards/crumbkit.toml is trew's write-index output at that commit. The profiles and the baseline did not change since the release the map named before, write-index reproduced the committed index at that release, and the new index differs from it only in its commit line, so the map takes and excepts no new rule. Merge this pull request once gate passes, so the next release pull request passes the standards test."

git checkout --quiet -b "$branch"
git add crumbkit-standards.toml standards/crumbkit.toml
GIT_AUTHOR_NAME=$author_name GIT_AUTHOR_EMAIL=$author_email \
  GIT_COMMITTER_NAME=$author_name GIT_COMMITTER_EMAIL=$author_email \
  git commit --quiet -m "$title" -m "$body"

# The checkout keeps no credentials, so the push sends the App token in the
# same header that actions/checkout would set.
header="AUTHORIZATION: basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 -w0)"
# $lease is empty or one word, so it is left unquoted to drop it when empty.
# shellcheck disable=SC2086
git -c "http.https://github.com/.extraheader=$header" \
  push --quiet $lease origin "HEAD:refs/heads/$branch"

gh pr create --repo "$REPOSITORY" --base main --head "$branch" \
  --title "$title" --body "$body"
