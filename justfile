set dotenv-load

# Run unit tests
test-unit:
    cargo test -p eric-sdk --lib --features no-linking

# Run integration tests (requires ERiC library)
# Prepend the ERiC library of `ERIC_PATH` so that a different ERiC version on the
# loader path can't be picked up at runtime (ABI mismatch leads to a segfault).
test-integration:
    LD_LIBRARY_PATH="${LIBRARY_PATH:-$ERIC_PATH/lib}${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
    DYLD_LIBRARY_PATH="${LIBRARY_PATH:-$ERIC_PATH/lib}${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}" \
    cargo test -p eric-sdk --test '*' -- --test-threads=1

# Run cargo check with env vars
check:
    cargo check

# Run cargo clippy with env vars
clippy:
    cargo clippy --all-targets --all-features

# Run cargo build with env vars
build:
    cargo build

# Run cargo build with env vars in release mode
build-release:
    cargo build --release

# Run cargo semver-checks with env vars
semver:
    cargo semver-checks

# Run cargo msrv with env vars
msrv:
    cargo msrv find

# Run cargo udeps with env vars
udeps:
    cargo +nightly udeps

# List the files that would be included in the package of a crate
package-list crate:
    cargo package -p {{crate}} --list

# Package a crate and verify it builds without the ERiC library (as on docs.rs)
package crate:
    cargo package -p {{crate}} --features no-linking

# Publish a crate to crates.io (runs `package` first)
publish crate: (package crate)
    cargo publish -p {{crate}} --features no-linking

# Generate bindings via bindgen
generate-bindings:
    cargo build -p eric-bindings --features generate-bindings

# Generate bindings via bindgen and save into eric-bindings/bindings (maintainers and CI)
# Requires ERIC_VERSION and HEADER_FILE (or ERIC_PATH); the ERiC library is not needed.
save-bindings:
    #!/usr/bin/env bash
    set -euo pipefail
    : "${ERIC_VERSION:?ERIC_VERSION must be set}"
    if [[ ! "$ERIC_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
      echo "Invalid ERIC_VERSION: $ERIC_VERSION" >&2
      exit 1
    fi
    host=$(rustc -vV | sed -n 's/^host: //p')
    arch=${host%%-*}
    case "$host" in
      *-linux-*) os=linux ;;
      *-apple-darwin) os=darwin ;;
      *-windows-*) os=windows ;;
      *) echo "Unsupported host: $host" >&2; exit 1 ;;
    esac
    version=$(echo "$ERIC_VERSION" | tr '.' '_')
    dest="{{justfile_directory()}}/eric-bindings/bindings/bindings_eric_${version}_${os}_${arch}.rs"
    # Force the build script to rerun: a cached build would skip writing the file
    cargo clean -p eric-bindings
    ERIC_BINDINGS_OUT="$dest" cargo build --locked -p eric-bindings --features generate-bindings,no-linking
    echo "Wrote $dest"
