#!/bin/sh
# phtokentracker installer for Linux and macOS.
#
#   curl --proto '=https' --tlsv1.2 -LsSf https://jeffthepineapple.github.io/purdue-hackers-usage/install.sh | sh
#   curl ... | sh -s -- --no-setup
#   curl ... | sh -s -- -- --yes --backfill 30d
#
# Everything lives inside main(), which runs on the last line, so a truncated
# download defines functions and executes nothing.

set -eu

REPO="jeffthepineapple/purdue-hackers-usage"
APP="phtt"

say() {
    if [ "$QUIET" = 0 ]; then
        printf '%s\n' "$*" >&2
    fi
}

warn() {
    printf 'phtt-install: warning: %s\n' "$*" >&2
}

err() {
    printf 'phtt-install: error: %s\n' "$*" >&2
    exit 1
}

need() {
    command -v "$1" >/dev/null 2>&1 || err "required command not found: $1"
}

usage() {
    cat <<'EOF'
phtt installer

Usage: install.sh [options] [-- <args for `phtt setup`>]

Options:
  --version <vX.Y.Z>  Install a specific release instead of the latest
  --no-setup          Install the binary but do not run `phtt setup`
  --modify-path       Append the install directory to your shell profile
  --dry-run           Print what would happen without downloading or changing anything
  --quiet             Print only warnings and errors
  --help              Show this help

Environment:
  PHTT_INSTALL_DIR    Install directory (default: $HOME/.local/bin)
  PHTT_RELEASE_BASE   Base URL that holds the archive and its .sha256 (for testing)

Arguments after `--` are passed to `phtt setup`, for example:
  curl ... | sh -s -- -- --yes --backfill 30d
EOF
}

detect_target() {
    os=$(uname -s)
    cpu=$(uname -m)

    case "$os" in
        Linux) os=linux ;;
        Darwin) os=darwin ;;
        *) err "unsupported operating system: $os (on Windows use install.ps1)" ;;
    esac

    case "$cpu" in
        x86_64 | amd64) cpu=x86_64 ;;
        aarch64 | arm64) cpu=aarch64 ;;
        *) err "unsupported CPU architecture: $cpu" ;;
    esac

    if [ "$os" = darwin ] && [ "$cpu" = x86_64 ]; then
        # A shell running under Rosetta reports x86_64 on an Apple silicon Mac.
        # Prefer the native build.
        if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ] \
            || [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
            cpu=aarch64
        fi
    fi

    if [ "$os" = darwin ]; then
        TARGET="$cpu-apple-darwin"
        return
    fi

    libc=gnu
    # musl's ldd prints its banner on stderr and exits non-zero.
    if ldd --version 2>&1 | grep -qi musl; then
        libc=musl
    fi
    if [ "$libc" = musl ] && [ "$cpu" != x86_64 ]; then
        err "no prebuilt binary for $cpu with musl libc; build from source with cargo"
    fi
    TARGET="$cpu-unknown-linux-$libc"
}

fetch() {
    # fetch <url> <dest>
    case "$1" in
        https://*)
            if command -v curl >/dev/null 2>&1; then
                curl --proto '=https' --tlsv1.2 -fsSL -o "$2" "$1"
            elif command -v wget >/dev/null 2>&1; then
                wget -q --https-only -O "$2" "$1"
            else
                err "need curl or wget to download files"
            fi
            ;;
        *)
            # Plain http is only reachable through PHTT_RELEASE_BASE.
            if command -v curl >/dev/null 2>&1; then
                curl -fsSL -o "$2" "$1"
            elif command -v wget >/dev/null 2>&1; then
                wget -q -O "$2" "$1"
            else
                err "need curl or wget to download files"
            fi
            ;;
    esac
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d ' ' -f 1
    else
        err "need sha256sum or shasum to verify the download"
    fi
}

profile_file() {
    case "${SHELL:-}" in
        */zsh) printf '%s\n' "${ZDOTDIR:-$HOME}/.zshrc" ;;
        */bash)
            if [ -f "$HOME/.bashrc" ]; then
                printf '%s\n' "$HOME/.bashrc"
            else
                printf '%s\n' "$HOME/.bash_profile"
            fi
            ;;
        *) printf '%s\n' "$HOME/.profile" ;;
    esac
}

handle_path() {
    case ":$PATH:" in
        *":$INSTALL_DIR:"*) return ;;
    esac

    line="export PATH=\"$INSTALL_DIR:\$PATH\""
    if [ "$MODIFY_PATH" = 1 ]; then
        profile=$(profile_file)
        if [ -f "$profile" ] && grep -qF "$line" "$profile"; then
            say "$INSTALL_DIR is already added in $profile; open a new shell to pick it up."
        else
            printf '\n# added by the phtt installer\n%s\n' "$line" >>"$profile"
            say "Added $INSTALL_DIR to PATH in $profile; open a new shell to pick it up."
        fi
        return
    fi

    warn "$INSTALL_DIR is not on your PATH."
    printf '  Add it with:  echo '"'"'%s'"'"' >> %s\n' "$line" "$(profile_file)" >&2
    printf '  or re-run the installer with --modify-path.\n' >&2
}

run_setup() {
    bin="$INSTALL_DIR/$APP"
    if [ -t 0 ]; then
        "$bin" setup "$@"
    elif ( : </dev/tty ) 2>/dev/null; then
        # Piped from curl: stdin is the script, so hand setup the terminal.
        "$bin" setup "$@" </dev/tty
    elif [ "$#" -gt 0 ]; then
        "$bin" setup "$@" </dev/null
    else
        warn "no terminal available for the interactive setup."
        say "Run \`$APP setup\` from a terminal to finish."
        return 0
    fi
}

main() {
    QUIET=0
    DRY_RUN=0
    NO_SETUP=0
    MODIFY_PATH=0
    VERSION=
    TMP=

    while [ "$#" -gt 0 ]; do
        case "$1" in
            --help | -h)
                usage
                exit 0
                ;;
            --version)
                [ "$#" -ge 2 ] || err "--version needs a value such as v0.1.0"
                VERSION=$2
                shift
                ;;
            --version=*) VERSION=${1#--version=} ;;
            --no-setup) NO_SETUP=1 ;;
            --modify-path) MODIFY_PATH=1 ;;
            --dry-run) DRY_RUN=1 ;;
            --quiet | -q) QUIET=1 ;;
            --)
                shift
                break
                ;;
            *) err "unknown option: $1 (see --help; setup arguments go after --)" ;;
        esac
        shift
    done

    if [ -n "$VERSION" ]; then
        case "$VERSION" in
            v*) ;;
            *) VERSION="v$VERSION" ;;
        esac
    fi

    [ -n "${HOME:-}" ] || err "HOME is not set"
    INSTALL_DIR=${PHTT_INSTALL_DIR:-$HOME/.local/bin}

    detect_target
    ARCHIVE="$APP-$TARGET.tar.xz"
    TOP="$APP-$TARGET"

    if [ -n "${PHTT_RELEASE_BASE:-}" ]; then
        BASE=${PHTT_RELEASE_BASE%/}
    elif [ -n "$VERSION" ]; then
        BASE="https://github.com/$REPO/releases/download/$VERSION"
    else
        BASE="https://github.com/$REPO/releases/latest/download"
    fi

    if [ "$DRY_RUN" = 1 ]; then
        printf 'target:      %s\n' "$TARGET"
        printf 'download:    %s/%s\n' "$BASE" "$ARCHIVE"
        printf 'checksum:    %s/%s.sha256\n' "$BASE" "$ARCHIVE"
        printf 'install to:  %s/%s\n' "$INSTALL_DIR" "$APP"
        if [ "$NO_SETUP" = 1 ]; then
            printf 'then:        nothing (--no-setup)\n'
        else
            printf 'then:        %s setup %s\n' "$APP" "$*"
        fi
        printf 'dry run: nothing was downloaded or changed.\n'
        return 0
    fi

    need uname
    need tar
    need xz
    need mktemp

    TMP=$(mktemp -d 2>/dev/null || mktemp -d -t phtt-install)
    trap 'rm -rf "$TMP"' EXIT
    trap 'exit 1' INT TERM HUP

    say "Installing $APP ($TARGET)${VERSION:+ $VERSION}"
    fetch "$BASE/$ARCHIVE" "$TMP/$ARCHIVE" || err "download failed: $BASE/$ARCHIVE"
    fetch "$BASE/$ARCHIVE.sha256" "$TMP/$ARCHIVE.sha256" || err "download failed: $BASE/$ARCHIVE.sha256"

    expected=$(cut -d ' ' -f 1 <"$TMP/$ARCHIVE.sha256" | head -n 1 | tr 'A-F' 'a-f')
    actual=$(sha256_of "$TMP/$ARCHIVE")
    if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
        err "checksum mismatch for $ARCHIVE (expected ${expected:-none}, got $actual); nothing was installed"
    fi
    say "Checksum verified."

    xz -dc "$TMP/$ARCHIVE" | tar -xf - -C "$TMP" || err "could not extract $ARCHIVE"
    [ -f "$TMP/$TOP/$APP" ] || err "archive does not contain $TOP/$APP"

    mkdir -p "$INSTALL_DIR" || err "cannot create $INSTALL_DIR (set PHTT_INSTALL_DIR to a writable directory)"
    # Copy beside the target, then rename: replacing a running binary in place can fail.
    cp "$TMP/$TOP/$APP" "$INSTALL_DIR/.$APP.new" || err "cannot write to $INSTALL_DIR"
    chmod 755 "$INSTALL_DIR/.$APP.new"
    mv -f "$INSTALL_DIR/.$APP.new" "$INSTALL_DIR/$APP"
    say "Installed $INSTALL_DIR/$APP"

    handle_path

    if [ "$NO_SETUP" = 1 ]; then
        say "Skipped setup. Run \`$APP setup\` when you are ready."
        return 0
    fi
    run_setup "$@"
}

main "$@"
