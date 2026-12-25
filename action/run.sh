#!/usr/bin/env bash
# Gets sito, finds out what is new and scans it. The settings come from action.yml.
# Has to work with the old Bash of macOS.
set -euo pipefail

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$GITHUB_ACTION_PATH/Cargo.toml" | head -n 1)

stop() {
    echo "::error title=sito::$1"
    exit 2
}

# ---- the program

check() {
    if command -v sha256sum >/dev/null; then sha256sum -c "$1"; else shasum -a 256 -c "$1"; fi
}

# Leaves the program in $sito. Fails if there is none for this version or system.
download() {
    case "$RUNNER_OS-$RUNNER_ARCH" in
        Linux-X64) target=x86_64-unknown-linux-musl ;;
        Linux-ARM64) target=aarch64-unknown-linux-musl ;;
        macOS-X64) target=x86_64-apple-darwin ;;
        macOS-ARM64) target=aarch64-apple-darwin ;;
        Windows-X64) target=x86_64-pc-windows-msvc ;;
        *) return 1 ;;
    esac
    archive="sito-$target.tar.gz"
    release="https://github.com/kamilrybacki/sito/releases/download/v$version"
    for file in "$archive" SHA256SUMS; do
        curl --proto '=https' -sSfL --retry 3 "$release/$file" -o "$folder/$file" || return 1
    done
    # Joined with `&&`, because Bash ignores `set -e` in here.
    (
        cd "$folder" && grep " $archive\$" SHA256SUMS >expected && check expected && tar -xzf "$archive"
    ) >/dev/null || stop "$archive is damaged"
    sito="$folder/sito"
}

# Takes half a minute, for versions without a release and rare systems.
compile() {
    command -v cargo >/dev/null || stop "There is no finished program for $RUNNER_OS on $RUNNER_ARCH, and no cargo."
    CARGO_TARGET_DIR="$folder/target" cargo install --quiet --locked --path "$GITHUB_ACTION_PATH" --root "$folder" ||
        stop "Could not compile sito, see the log."
    sito="$folder/bin/sito"
}

sito=$(command -v sito || true)
if [ -z "$sito" ] || [ "$("$sito" --version 2>/dev/null)" != "sito $version" ]; then
    folder=$(mktemp -d)
    download 2>/dev/null || compile
fi

# ---- what is new

# In a container, the files belong to somebody else and Git refuses to look at them.
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0="$GITHUB_WORKSPACE"

since=""
if [ "$SITO_CHANGES_ONLY" = true ]; then
    case "$SITO_EVENT" in
        pull_request | pull_request_target)
            # Usually a merge of the pull request is checked out. Its first parent is the other branch
            # as it is right now. actions/checkout doesn't fetch it, but its name is known.
            parents=$(git cat-file -p HEAD | sed -n 's/^parent //p')
            if [ "$(echo "$parents" | wc -l)" -gt 1 ]; then
                since=$(echo "$parents" | head -n 1)
            else
                since=$SITO_PULL_BASE
            fi
            ;;
        push) since=$SITO_BEFORE ;;
    esac
    # A new branch has no commit before it.
    case "$since" in *[!0]*) ;; *) since="" ;; esac
    if [ -n "$since" ] && ! git cat-file -e "$since^{commit}" 2>/dev/null &&
        ! git fetch --quiet --depth=1 origin "$since"; then
        echo "::notice title=sito::Could not fetch what was there before, so all files are scanned."
        since=""
    fi
fi

# ---- the scan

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
        echo "because it stays in the history. If it isn't, add the comment \`sito:allow\` to the line."
    } >>"$GITHUB_STEP_SUMMARY"
    [ "$SITO_FAIL" != true ] || exit 1
fi
