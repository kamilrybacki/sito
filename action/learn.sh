#!/usr/bin/env bash
# Learns from the repository and proposes the result as a pull request. The settings come from
# learn/action.yml.
set -euo pipefail

# shellcheck source=action/get.sh
source "$(dirname "$0")/get.sh"

case "$SITO_EVENT" in
    pull_request | pull_request_target)
        stop "Learning is for your own branches. In a pull request, strangers could teach sito to look away."
        ;;
esac

# What is waiting for a review already doesn't have to be learned, or asked, again.
number=$(gh pr list --head "$SITO_BRANCH" --state open --json number,isCrossRepository \
    --jq 'map(select(.isCrossRepository | not)) | .[0].number // empty' || true)
if [ -n "$number" ] && git fetch --quiet --depth=1 origin "$SITO_BRANCH"; then
    git checkout --quiet FETCH_HEAD -- .sito 2>/dev/null || true
fi

arguments=(learn)
while IFS= read -r skipped; do
    [ -z "$skipped" ] || arguments+=(--skip "$skipped")
done <<<"$SITO_SKIP"
while IFS= read -r path; do
    [ -z "$path" ] || arguments+=("$path")
done <<<"$SITO_PATH"

report=$(mktemp)
"$sito" "${arguments[@]}" | tee "$report" || stop "Learning did not work, see the log."
{
    echo "### sito learn"
    echo
    sed 's/$/  /' "$report"
} >>"$GITHUB_STEP_SUMMARY"

changed=false
if [ -d .sito ]; then
    git add --force .sito
    git diff --cached --quiet -- .sito || changed=true
fi
echo "changed=$changed" >>"$GITHUB_OUTPUT"
[ "$changed" = true ] && [ "$SITO_PROPOSE" = true ] || exit 0

git checkout --quiet -B "$SITO_BRANCH"
git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit --quiet --message "chore: sito learned from this repository" -- .sito
git push --quiet --force origin "HEAD:refs/heads/$SITO_BRANCH" ||
    stop "Could not push the branch $SITO_BRANCH. The job needs the permission 'contents: write'."
[ -z "$number" ] || exit 0

body=$(mktemp)
{
    sed 's/$/  /' "$report"
    echo
    echo "\`.sito/labels.csv\` says what was learned and where it comes from. \`yes\` is a secret, \`no\` isn't one."
    echo "**Look at the lines that say \`no\`**, because sito will overlook strings like these. Delete the lines"
    echo "that are wrong together with \`.sito/weights.bin\`, and run \`sito learn\` again."
    echo
    echo "\`.sito/always.txt\` has the names of secrets that no network can learn, if there are any. Everything that"
    echo "stands behind such a name is reported, so delete those that say too little."
    echo
    echo "Once this is merged, it counts for all scans."
} >"$body"
if ! gh pr create --head "$SITO_BRANCH" --base "$SITO_TARGET" --title "sito learned from this repository" --body-file "$body"; then
    # Many repositories don't let workflows open pull requests.
    link="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/compare/$SITO_TARGET...$SITO_BRANCH?expand=1"
    echo "::notice title=sito::The result is in the branch $SITO_BRANCH. Open the pull request yourself: $link"
    echo "[Open the pull request]($link)" >>"$GITHUB_STEP_SUMMARY"
fi
