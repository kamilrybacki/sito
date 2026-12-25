# shellcheck shell=bash
# Leaves the program that belongs to this version of the action in $sito. For `source`.
# Has to work with the old Bash of macOS.

home=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$home/Cargo.toml" | head -n 1)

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
    CARGO_TARGET_DIR="$folder/target" cargo install --quiet --locked --path "$home" --root "$folder" ||
        stop "Could not compile sito, see the log."
    sito="$folder/bin/sito"
}

sito=$(command -v sito || true)
if [ -z "$sito" ] || [ "$("$sito" --version 2>/dev/null)" != "sito $version" ]; then
    folder=$(mktemp -d)
    download 2>/dev/null || compile
fi

# In a container, the files belong to somebody else and Git refuses to look at them.
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0="$GITHUB_WORKSPACE"
