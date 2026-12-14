#!/bin/sh
# Cross-build the speaker profile for the phone (aarch64, Debian trixie) in Docker.
#
#   ./build-aarch64.sh            release build -> out/duo2_speakers.so, out/speaker-measure
#   ./build-aarch64.sh test       the unit tests (host target, same image)
#   ./build-aarch64.sh check      rustfmt --check and clippy (no warnings)
#   JOBS=4 ./build-aarch64.sh     fewer parallel jobs (default 10)
#
# The image is the compositor's (compositor/duo-wc/Dockerfile: the toolchain and
# the arm64 libc); it is built here when it is not there yet.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
image=duo-wc-cross:trixie
cache=${XDG_CACHE_HOME:-$HOME/.cache}/duo-wc-cargo
jobs=${JOBS:-10}
mkdir -p "$cache" "$here/out"

if ! docker image inspect "$image" >/dev/null 2>&1; then
    docker build -t "$image" "$here/../compositor/duo-wc"
fi

run() {
    docker run --rm --user "$(id -u):$(id -g)" \
        -e CARGO_HOME=/cargo -e HOME=/tmp \
        -v "$cache:/cargo" -v "$here:/src" -w /src \
        "$image" "$@"
}

case "${1:-build}" in
build)
    run cargo build --release --locked -j "$jobs" --target aarch64-unknown-linux-gnu
    built=$here/target/aarch64-unknown-linux-gnu/release
    cp "$built/libduo2_speakers.so" "$here/out/duo2_speakers.so"
    cp "$built/speaker-measure" "$here/out/speaker-measure"
    ls -l "$here/out"
    ;;
test)
    run cargo test --locked -j "$jobs"
    ;;
check)
    run cargo fmt --check
    run cargo clippy --locked -j "$jobs" --all-targets -- -D warnings
    ;;
*)
    echo "usage: $0 [build|test|check]" >&2
    exit 2
    ;;
esac
