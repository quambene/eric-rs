use std::{
    env, io,
    path::{Path, PathBuf},
};

/// ERiC version used when `ERIC_VERSION` is not set on docs.rs.
#[cfg(not(feature = "generate-bindings"))]
const LATEST_VERSION: &str = "45.2.6.0";

pub fn main() -> io::Result<()> {
    #[cfg(feature = "generate-bindings")]
    generate_bindings()?;

    #[cfg(not(feature = "generate-bindings"))]
    select_bindings()?;

    Ok(())
}

/// Select existing bindings from `bindings/` by ERiC version and target.
///
/// The file name is `bindings_eric_<version>_<os>_<arch>.rs`, with the dots of
/// the version replaced by underscores and `darwin` for macOS, e.g.
/// `bindings_eric_45_2_6_0_linux_x86_64.rs`.
#[cfg(not(feature = "generate-bindings"))]
fn select_bindings() -> io::Result<()> {
    println!("cargo:rerun-if-env-changed=ERIC_VERSION");

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH")
        .expect("environment variable `CARGO_CFG_TARGET_ARCH` not set");
    let target_os = env::var("CARGO_CFG_TARGET_OS")
        .expect("environment variable `CARGO_CFG_TARGET_OS` not set");

    let eric_version = match env::var("ERIC_VERSION") {
        Ok(version) => version,
        Err(_) if env::var("DOCS_RS").is_ok() => LATEST_VERSION.to_owned(),
        Err(_) => panic!("environment variable `ERIC_VERSION` not set"),
    };

    if !is_valid_version(&eric_version) {
        panic!("Invalid ERIC_VERSION={eric_version:?}; expected a version like 45.2.6.0");
    }

    println!(
        "Select bindings for Eric version {eric_version} and target {target_os}/{target_arch}"
    );

    let bindings_file = bindings_file_name(&eric_version, &target_os, &target_arch);
    let root_dir =
        env::var("CARGO_MANIFEST_DIR").expect("environment variable `CARGO_MANIFEST_DIR` not set");
    let bindings_path = Path::new(&root_dir).join("bindings").join(&bindings_file);

    if !bindings_path.is_file() {
        panic!(
            "Missing bindings for Eric version {eric_version} and target \
             {target_os}/{target_arch} (expected eric-bindings/bindings/{bindings_file})"
        );
    }

    println!("cargo:rerun-if-changed={}", bindings_path.display());

    #[cfg(not(feature = "no-linking"))]
    {
        let eric_path = env::var("ERIC_PATH").expect("environment variable `ERIC_PATH` not set");
        emit_link_instructions(&eric_path);
    }

    let out_dir = env::var("OUT_DIR").expect("environment variable `OUT_DIR` not set");
    let bindings_target = PathBuf::from(out_dir).join("bindings.rs");

    std::fs::copy(&bindings_path, &bindings_target).unwrap_or_else(|_| {
        panic!(
            "Can't copy file from {} to {}",
            bindings_path.display(),
            bindings_target.display(),
        )
    });

    Ok(())
}

/// Checks for a version of four numeric parts, e.g. `45.2.6.0`.
///
/// The version is part of a file path, so this also rules out path traversal.
#[cfg(not(feature = "generate-bindings"))]
fn is_valid_version(version: &str) -> bool {
    let parts = version.split('.').collect::<Vec<_>>();
    parts.len() == 4
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(not(feature = "generate-bindings"))]
fn bindings_file_name(version: &str, target_os: &str, target_arch: &str) -> String {
    // Keep the existing file names: `darwin` instead of `macos`
    let os = match target_os {
        "macos" => "darwin",
        other => other,
    };

    format!(
        "bindings_eric_{}_{}_{}.rs",
        version.replace('.', "_"),
        os,
        target_arch
    )
}

/// Generate bindings on-the-fly
#[cfg(feature = "generate-bindings")]
fn generate_bindings() -> io::Result<()> {
    let header_file = get_header_file();

    #[cfg(not(feature = "no-linking"))]
    {
        let eric_path = env::var("ERIC_PATH").expect("environment variable `ERIC_PATH` not set");
        emit_link_instructions(&eric_path);
    }

    println!("cargo:rerun-if-env-changed=ERIC_PATH");
    println!("cargo:rerun-if-env-changed=HEADER_FILE");
    println!("cargo:rerun-if-env-changed=ERIC_BINDINGS_OUT");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_BINDGEN_COMMENTS");
    println!("cargo:rerun-if-changed={}", header_file.display());

    let header = header_file.to_str().expect("Can't convert path to string");
    let include_comments = env::var("CARGO_FEATURE_BINDGEN_COMMENTS").is_ok();

    let bindings = bindgen::Builder::default()
        .header(header)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate_comments(include_comments)
        .generate()
        .expect("Can't generate bindings");

    let out_dir = env::var("OUT_DIR").expect("environment variable `OUT_DIR` not set");
    let output_path = PathBuf::from(out_dir);

    bindings
        .write_to_file(output_path.join("bindings.rs"))
        .expect("Can't write bindings");

    // Maintainers and CI: also write the bindings to a stable path, e.g.
    // `bindings/bindings_eric_<version>_<os>_<arch>.rs` (see `just save-bindings`).
    // A relative path is resolved against the package directory.
    if let Ok(bindings_out) = env::var("ERIC_BINDINGS_OUT") {
        bindings
            .write_to_file(&bindings_out)
            .unwrap_or_else(|_| panic!("Can't write bindings to {bindings_out}"));
    }

    Ok(())
}

/// Emit cargo link instructions for the ERiC shared library.
///
/// Note: `cargo:rustc-link-arg` from a library crate's build script does not
/// propagate to the final binary. Runtime library paths (rpath on macOS,
/// LD_LIBRARY_PATH on Linux) must be set by the binary crate's build script
/// or by the user's environment.
#[cfg(not(feature = "no-linking"))]
fn emit_link_instructions(eric_path_str: &str) {
    let eric_path = Path::new(eric_path_str);
    let library_name = get_library_name();
    let library_path = get_library_path(eric_path);
    let header_file = get_header_file();

    println!("cargo:rustc-link-search={}", library_path.display());
    println!("cargo:rustc-link-lib={}", library_name);

    // Rerun build script if relevant environment variables change.
    println!("cargo:rerun-if-env-changed=ERIC_PATH");
    println!("cargo:rerun-if-env-changed=LIBRARY_NAME");
    println!("cargo:rerun-if-env-changed=LIBRARY_PATH");
    println!("cargo:rerun-if-env-changed=HEADER_FILE");

    // Rerun build script if file itself changes.
    println!("cargo:rerun-if-changed={}", header_file.display());
}

#[cfg(not(feature = "no-linking"))]
fn get_library_name() -> String {
    env::var("LIBRARY_NAME").unwrap_or_else(|_| "ericapi".to_owned())
}

#[cfg(not(feature = "no-linking"))]
fn get_library_path(eric_path: &Path) -> PathBuf {
    env::var("LIBRARY_PATH")
        .ok()
        .map(PathBuf::from)
        .unwrap_or_else(|| eric_path.join("lib"))
}

/// The header file: `HEADER_FILE`, otherwise `$ERIC_PATH/include/ericapi.h`.
///
/// `ERIC_PATH` is not needed if `HEADER_FILE` is set, e.g. when generating
/// bindings from the headers only (`generate-bindings` with `no-linking`).
#[cfg(any(feature = "generate-bindings", not(feature = "no-linking")))]
fn get_header_file() -> PathBuf {
    if let Ok(header_file) = env::var("HEADER_FILE") {
        return PathBuf::from(header_file);
    }

    let eric_path =
        env::var("ERIC_PATH").expect("environment variable `HEADER_FILE` or `ERIC_PATH` not set");

    Path::new(&eric_path).join("include").join("ericapi.h")
}
