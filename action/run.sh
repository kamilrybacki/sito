#!/usr/bin/env bash
# Finds out what is new and scans it. The settings come from action.yml.
# Has to work with the old Bash of macOS.
set -euo pipefail

# shellcheck source=action/get.sh
source "$(dirname "$0")/get.sh"

# ---- what was there before

base=""
case "$SITO_EVENT" in
    pull_request | pull_request_target)
        # Usually a merge of the pull request is checked out. Its first parent is the other branch
        # as it is right now. actions/checkout doesn't fetch it, but its name is known.
        parents=$(git cat-file -p HEAD | sed -n 's/^parent //p')
        if [ "$(echo "$parents" | wc -l)" -gt 1 ]; then
            base=$(echo "$parents" | head -n 1)
        else
            base=$SITO_PULL_BASE
        fi
        ;;
    push) base=$SITO_BEFORE ;;
esac
# A new branch or tag has no commit before it. Then only what the main branch doesn't have is new.
case "$base" in
    *[!0]*) ;;
    *)
        base=""
        if [ "$SITO_EVENT" = push ] && [ -n "$SITO_DEFAULT_BRANCH" ] && [ "$SITO_REF" != "refs/heads/$SITO_DEFAULT_BRANCH" ] &&
            git fetch --quiet --depth=1 origin "refs/heads/$SITO_DEFAULT_BRANCH"; then
            base=$(git rev-parse FETCH_HEAD)
        fi
        ;;
esac
if [ -n "$base" ] && ! git cat-file -e "$base^{commit}" 2>/dev/null &&
    ! git fetch --quiet --depth=1 origin "$base"; then
    echo "::notice title=sito::Could not fetch what was there before, so all files are scanned."
    base=""
fi
since=""
[ "$SITO_CHANGES_ONLY" != true ] || since=$base

# ---- what sito learned here

case "$SITO_EVENT" in
    pull_request | pull_request_target)
        # Whoever opens a pull request must not bring weights that let their own secrets through. So the
        # ones of the other branch count. An empty name stands for the weights in the program.
        export SITO_LEARNED_WEIGHTS_FILE=""
        if [ -n "$base" ] && git cat-file -e "$base:.sito/weights.bin" 2>/dev/null; then
            SITO_LEARNED_WEIGHTS_FILE=$(mktemp)
            git cat-file blob "$base:.sito/weights.bin" >"$SITO_LEARNED_WEIGHTS_FILE"
        fi
        # The list of what is always secret can only add something, so new lines count as well. But taking one
        # away in the same pull request changes nothing.
        if [ -n "$base" ] && git cat-file -e "$base:.sito/always.txt" 2>/dev/null; then
            always=$(mktemp)
            # Up to version 1.4, it had the shorter name.
            own=${SITO_ALWAYS_SECRET_FILE-${SITO_ALWAYS:-}}
            [ -z "$own" ] || cat "$own" >"$always"
            git cat-file blob "$base:.sito/always.txt" >>"$always"
            export SITO_ALWAYS_SECRET_FILE=$always
        fi
        ;;
esac

# ---- the scan

[ "$SITO_BY_NAME" != false ] || export SITO_BUILT_IN_SECRET_NAMES=off
arguments=(scan --github)
[ "$SITO_CAREFUL" != true ] || arguments+=(--careful)
[ -z "$since" ] || arguments+=(--since "$since")
while IFS= read -r skipped; do
    [ -z "$skipped" ] || arguments+=(--skip "$skipped")
done <<<"$SITO_SKIP"
while IFS= read -r path; do
    [ -z "$path" ] || arguments+=("$path")
done <<<"$SITO_PATH"

list=$(mktemp)
code=0
"$sito" "${arguments[@]}" | tee "$list" || code=${PIPESTATUS[0]}
[ "$code" -le 1 ] || stop "The scan did not work, see the log."

secrets=$(grep -c '^::error file=' "$list" || true)
echo "secrets=$secrets" >>"$GITHUB_OUTPUT"
if [ "$secrets" -gt 0 ]; then
    {
        echo "### sito found $secrets possible secret(s)"
        echo
        echo "If one is real, replace it with a new one where it comes from. Deleting the line isn't enough,"
        echo "because it stays in the history. If it isn't, add the comment \`sito:allow\` to the line. Sito can"
        echo "[learn](https://github.com/kamilrybacki/sito/blob/main/docs/pages/learning.md) from these comments."
    } >>"$GITHUB_STEP_SUMMARY"
    [ "$SITO_FAIL" != true ] || exit 1
fi
