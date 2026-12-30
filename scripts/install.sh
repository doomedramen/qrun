#!/bin/sh
# Installs qrun @VERSION@, a queue for heavy jobs: https://github.com/doomedramen/qrun
#
#   curl -LsSf https://github.com/doomedramen/qrun/releases/latest/download/install.sh | sh
#
# It downloads the archive for this system, compares it with the checksum below, and puts the program `qrun` into
# ~/.local/bin. It asks nothing, needs no rights and changes no other file. If it fails, all is as before. A qrun that
# is there already is replaced, also while it runs jobs: they go on.
#
#   QRUN_INSTALL_DIR     another folder for the program, as a full path
#   QRUN_INSTALL_FROM    another address, or a folder, that has the archive

fail() {
    echo "qrun was not installed: $1" >&2
    exit 1
}

# Takes away the temporary folder, and after an error also the folders that were made for the program.
clean_up() {
    [ -z "$tmp" ] || rm -rf "$tmp"
    [ ! -d "$made" ] || find "$made" -depth -type d -exec rmdir {} \;
}

main() {
    set -eu
    version=@VERSION@
    from=${QRUN_INSTALL_FROM:-https://github.com/doomedramen/qrun/releases/download/v$version}
    dir=${QRUN_INSTALL_DIR:-${HOME:-}/.local/bin}
    dir=${dir%/}
    [ $# -eq 0 ] || fail "install.sh takes no arguments. Its first lines say what can be set"
    [ -n "${QRUN_INSTALL_DIR:-}${HOME:-}" ] || fail "HOME is not set. Name a folder in QRUN_INSTALL_DIR"
    # A shell that starts can run such a name as a command, and a colon ends a folder in PATH. Before any line shows the name.
    case $dir in
        *[\`\$\"\\:]* | *"
"*) fail 'a folder on PATH cannot have a backquote, $, ", a backslash, a colon or a line break in its name. Name another one in QRUN_INSTALL_DIR' ;;
        /*) ;;
        '') fail "/ is not a folder for programs. Name another one in QRUN_INSTALL_DIR" ;;
        *) fail "the folder has to be a full path, and this is not: $dir" ;;
    esac

    system=$(uname -s)
    cpu=$(uname -m)
    # Under Rosetta, uname names the wrong processor.
    if [ "$system" = Darwin ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then cpu=arm64; fi
    case $system/$cpu in
        Darwin/arm64) target=aarch64-apple-darwin sum=@aarch64-apple-darwin@ ;;
        Darwin/x86_64) target=x86_64-apple-darwin sum=@x86_64-apple-darwin@ ;;
        Linux/aarch64) target=aarch64-unknown-linux-musl sum=@aarch64-unknown-linux-musl@ ;;
        Linux/x86_64) target=x86_64-unknown-linux-musl sum=@x86_64-unknown-linux-musl@ ;;
        MINGW*/* | MSYS*/* | CYGWIN*/*) fail "Windows is not supported" ;;
        *) fail "there is no ready-made one for $system on $cpu. With Rust: cargo install --locked qrun" ;;
    esac
    name=qrun-$version-$target
    if command -v sha256sum >/dev/null; then
        sha256=sha256sum
    elif command -v shasum >/dev/null; then
        sha256="shasum -a 256"
    else
        fail "neither sha256sum nor shasum is here, so the download could not be checked"
    fi

    # `mv` would follow a link to a folder, and a link to a file belongs to whoever made it.
    if [ -L "$dir/qrun" ]; then fail "$dir/qrun is a link. Remove it, or name another folder in QRUN_INSTALL_DIR"; fi
    if [ -d "$dir/qrun" ]; then fail "$dir/qrun is a folder"; fi

    tmp=
    made=
    trap clean_up EXIT
    trap 'fail "it was stopped"' HUP INT PIPE TERM
    if [ ! -d "$dir" ]; then
        made=$dir
        while [ ! -e "${made%/*}/" ]; do made=${made%/*}; done
        mkdir -p "$dir" || fail "could not make the folder $dir"
    fi
    # In the same folder, because only there `mv` puts the program in place in one step.
    tmp=$(mktemp -d "$dir/.qrun-install.XXXXXX") || fail "could not write into the folder $dir"

    case $from in
        *://*)
            if command -v curl >/dev/null; then
                curl -fsSL --connect-timeout 30 --speed-time 60 "$from/$name.tar.gz" >"$tmp/archive"
            elif command -v wget >/dev/null; then
                wget -q -t 3 -T 60 -O - "$from/$name.tar.gz" >"$tmp/archive"
            else
                fail "neither curl nor wget is here to download it"
            fi
            ;;
        *) cp "$from/$name.tar.gz" "$tmp/archive" ;;
    esac || fail "could not get $from/$name.tar.gz"
    found=$($sha256 <"$tmp/archive") || fail "$sha256 does not work, so the download could not be checked"
    [ "${found%% *}" = "$sum" ] || fail "the checksum of $from/$name.tar.gz is wrong"

    tar -xzf "$tmp/archive" -C "$tmp" "$name/qrun" || fail "could not unpack $name.tar.gz"
    [ "$("$tmp/$name/qrun" --version)" = "qrun $version" ] || fail "the new one does not start on this system"
    # Never `cp`: on macOS a program that is overwritten while it runs cannot be started again.
    # From here to the end of the cleaning up a signal is too late to stop it.
    trap '' HUP INT PIPE TERM
    mv -f "$tmp/$name/qrun" "$dir/qrun" || fail "could not put it into $dir"
    made=
    clean_up
    tmp=
    trap - HUP INT PIPE TERM

    echo "qrun $version is installed: $dir/qrun"
    first=$(command -v qrun) || first=
    if [ "$first" = "$dir/qrun" ] || [ "$first" -ef "$dir/qrun" ]; then
        echo "Try it: qrun run -- echo hello"
        return
    fi
    # Together these are read by a new terminal, a login shell and the shell of an agent. One is not enough: a login bash
    # does not read .bashrc, another one reads nothing else, and in a login zsh the system can set PATH after .zshenv.
    login=.profile
    for file in .bash_login .bash_profile; do
        if [ -e "${HOME:-}/$file" ]; then login=$file; fi
    done
    # zsh reads its files in ZDOTDIR instead. If ~/.zshenv is what sets that, zsh has read that one before.
    zdotdir=${ZDOTDIR:-}
    zdotdir=${zdotdir%/}
    case $zdotdir/ in
        "${HOME:-~}"/*) zdotdir="~${zdotdir#"$HOME"}" ;;
        /?*) ;;
        *) zdotdir="~" ;;
    esac
    zshenv=$zdotdir/.zshenv
    if grep -q ZDOTDIR "${HOME:-}/.zshenv" 2>/dev/null; then zshenv="~/.zshenv"; fi
    case ${SHELL:-} in
        */zsh) files="both $zshenv and $zdotdir/.zprofile (make them if they are not there)" ;;
        */fish) files="~/.config/fish/config.fish (make it if it is not there)" ;;
        */bash | '') files="both ~/.bashrc and ~/$login (make them if they are not there)" ;;
        *) files="~/.profile (make it if it is not there)" ;;
    esac
    if [ -n "$first" ]; then
        echo "But the command qrun is still another one, $first. Remove that, or put this line at the end of $files, then restart terminals and agents:"
    else
        echo "That folder is not on your PATH. Put this line at the end of $files, then restart terminals and agents:"
    fi
    echo "export PATH=\"$dir:\$PATH\""
}

main "$@"
