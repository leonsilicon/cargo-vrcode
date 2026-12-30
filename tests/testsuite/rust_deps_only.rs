//! Tests for `-Zrust-deps-only`.

use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};

use crate::prelude::*;
use cargo_test_support::{Project, project, registry::Package};

const VARIABLE: &str = "CARGO_VRCODE_RUST_DEPS_ONLY";

fn manifest(name: &str, crate_types: &str) -> String {
    format!(
        r#"
            [package]
            name = "{name}"
            version = "1.0.0"
            edition = "2021"

            [lib]
            crate-type = [{crate_types}]
        "#
    )
}

/// `both` and `only-c` are from a registry, `own` is a path dependency.
fn libraries() -> Project {
    let all = "'lib', 'cdylib', 'staticlib'";
    Package::new("both", "1.0.0")
        .file("Cargo.toml", &manifest("both", all))
        .file("src/lib.rs", "pub fn both() {}")
        .publish();
    project()
        .file(
            "Cargo.toml",
            r#"
                [package]
                name = "foo"
                version = "0.1.0"
                edition = "2021"

                [dependencies]
                both = "1"
                own.path = "own"
            "#,
        )
        .file("src/main.rs", "fn main() { both::both(); own::own(); }")
        .file("own/Cargo.toml", &manifest("own", all))
        .file("own/src/lib.rs", "pub fn own() {}")
        .build()
}

/// The commands that build a crate.
#[track_caller]
fn commands(stderr: Vec<u8>, krate: &str) -> Vec<String> {
    let stderr = String::from_utf8(stderr).unwrap();
    let name = format!("--crate-name {krate} ");
    let commands = stderr.lines().filter(|line| line.contains(&name));
    let commands = Vec::from_iter(commands.map(str::to_string));
    assert!(!commands.is_empty(), "{krate} was not built:\n{stderr}");
    commands
}

fn has_c_library(command: &str) -> bool {
    let cdylib = command.contains("--crate-type cdylib");
    assert_eq!(cdylib, command.contains("--crate-type staticlib"));
    assert!(command.contains("--crate-type lib"));
    cdylib
}

#[cargo_test]
fn all_crate_types_without_the_flag() {
    let p = libraries();
    let stderr = p.cargo("build -v").run().stderr;
    for krate in ["both", "own"] {
        for command in commands(stderr.clone(), krate) {
            assert!(has_c_library(&command), "{command}");
        }
    }
}

#[cargo_test]
fn no_c_libraries_of_dependencies() {
    let p = libraries();
    let by_variable = p.cargo("build -v").env(VARIABLE, "1").run().stderr;
    p.build_dir().rm_rf();
    let by_flag = p
        .cargo("build -v -Zrust-deps-only")
        .masquerade_as_nightly_cargo(&["rust-deps-only"])
        .run()
        .stderr;
    for stderr in [by_variable, by_flag] {
        for command in commands(stderr.clone(), "both") {
            assert!(!has_c_library(&command), "{command}");
        }
        for command in commands(stderr, "own") {
            assert!(has_c_library(&command), "{command}");
        }
    }
    p.process(p.bin("foo")).run();
}

#[cargo_test]
fn requested_packages_have_all_crate_types() {
    let p = libraries();
    let stderr = p.cargo("build -v -p both").env(VARIABLE, "1").run().stderr;
    let commands = commands(stderr, "both");
    assert_eq!(commands.len(), 1);
    assert!(has_c_library(&commands[0]));
    let library = format!("{DLL_PREFIX}both{DLL_SUFFIX}");
    assert!(p.target_debug_dir().join(library).is_file());

    // As a dependency it is another unit, so that this does not replace the C library.
    p.cargo("build").env(VARIABLE, "1").run();
    p.process(p.bin("foo")).run();
}

#[cargo_test]
fn libraries_only_for_c_stay() {
    Package::new("only-c", "1.0.0")
        .file("Cargo.toml", &manifest("only-c", "'cdylib'"))
        .file("src/lib.rs", "")
        .publish();
    let p = project()
        .file(
            "Cargo.toml",
            r#"
                [package]
                name = "foo"
                version = "0.1.0"
                edition = "2021"

                [dependencies]
                only-c = "1"
            "#,
        )
        .file("src/lib.rs", "")
        .build();
    let stderr = p.cargo("build -v").env(VARIABLE, "1").run().stderr;
    for command in commands(stderr, "only_c") {
        assert!(command.contains("--crate-type cdylib"), "{command}");
    }
}
