//! Tests for `-Zstable-workspace-ids`.

use crate::prelude::*;
use cargo_test_support::{Project, basic_manifest, project, registry::Package, str};

const VARIABLE: &str = "CARGO_VRCODE_STABLE_IDS";

/// What `cargo <command> -v` writes when it has to build everything.
#[track_caller]
fn build(p: &Project, command: &str, stable: bool) -> String {
    let directory = p.root().join("target-of-build");
    if directory.exists() {
        directory.rm_rf();
    }
    let mut execs = p.cargo(command);
    execs.arg("-v").env("CARGO_TARGET_DIR", &directory);
    if stable {
        execs.env(VARIABLE, "1");
    }
    String::from_utf8(execs.run().stderr).unwrap()
}

/// The `-C metadata` of all units of a crate.
#[track_caller]
fn ids(output: &str, krate: &str) -> Vec<String> {
    let name = format!("--crate-name {krate} ");
    let mut ids = Vec::new();
    for line in output.lines().filter(|line| line.contains(&name)) {
        let (_, rest) = line.split_once("-C metadata=").unwrap();
        ids.push(rest.split_whitespace().next().unwrap().to_string());
    }
    assert!(!ids.is_empty(), "{krate} was not built:\n{output}");
    ids.sort();
    ids
}

fn leaf(default: &str) -> String {
    format!(
        r#"
            [package]
            name = "leaf"
            version = "0.1.0"
            edition = "2021"

            [features]
            default = [{default}]
            x = []
        "#
    )
}

fn member(name: &str, dependencies: &str) -> String {
    format!(
        r#"
            [package]
            name = "{name}"
            version = "0.1.0"
            edition = "2021"

            [dependencies]
            {dependencies}
        "#
    )
}

/// `app` needs `mid`, which needs `leaf`.
fn chain() -> Project {
    project()
        .file(
            "Cargo.toml",
            r#"
                [workspace]
                members = ["app", "mid", "leaf"]
                resolver = "2"
            "#,
        )
        .file("app/Cargo.toml", &member("app", "mid.path = '../mid'"))
        .file("app/src/main.rs", "fn main() { mid::name(); }")
        .file("mid/Cargo.toml", &member("mid", "leaf.path = '../leaf'"))
        .file("mid/src/lib.rs", "pub fn name() { leaf::name() }")
        .file("leaf/Cargo.toml", &leaf(""))
        .file("leaf/src/lib.rs", "pub fn name() {}")
        .build()
}

#[cargo_test]
fn other_members_do_not_count() {
    let p = chain();
    let usual = build(&p, "build", false);
    let stable = build(&p, "build", true);
    p.change_file("leaf/Cargo.toml", &leaf("'x'"));
    let usual_after = build(&p, "build", false);
    let stable_after = build(&p, "build", true);

    for krate in ["app", "mid", "leaf"] {
        assert_ne!(ids(&usual, krate), ids(&usual_after, krate), "{krate}");
    }
    assert_eq!(ids(&stable, "app"), ids(&stable_after, "app"));
    assert_eq!(ids(&stable, "mid"), ids(&stable_after, "mid"));
    // Its own features do.
    assert_ne!(ids(&stable, "leaf"), ids(&stable_after, "leaf"));
}

#[cargo_test]
fn flag_does_the_same_as_the_variable() {
    let p = chain();
    let variable = build(&p, "build", true);
    let flag = p
        .cargo("build -v -Zstable-workspace-ids")
        .masquerade_as_nightly_cargo(&["stable-workspace-ids"])
        .run();
    let flag = String::from_utf8(flag.stderr).unwrap();
    for krate in ["app", "mid", "leaf"] {
        assert_eq!(ids(&variable, krate), ids(&flag, krate), "{krate}");
    }
}

#[cargo_test]
fn flag_needs_nightly() {
    chain()
        .cargo("build -Zstable-workspace-ids")
        .with_status(101)
        .with_stderr_data(str![[r#"
[ERROR] the `-Z` flag is only accepted on the nightly channel of Cargo, but this is the `stable` channel
...

"#]])
        .run();
}

#[cargo_test]
fn dependencies_from_elsewhere_count() {
    Package::new("bar", "1.0.0").feature("x", &[]).publish();
    // A path dependency that is not a member.
    let outer = project()
        .at("outer")
        .file("Cargo.toml", &leaf("").replace("leaf", "outer"))
        .file("src/lib.rs", "")
        .build();
    let two = |bar: &str| member("two", &format!("bar = {{ version = '1'{bar} }}"));
    let p = project()
        .file(
            "Cargo.toml",
            r#"
                [workspace]
                members = ["app", "one", "two"]
                resolver = "2"
            "#,
        )
        .file(
            "app/Cargo.toml",
            &member("app", "one.path = '../one'\ntwo.path = '../two'"),
        )
        .file("app/src/main.rs", "fn main() {}")
        .file(
            "one/Cargo.toml",
            &member("one", "outer.path = '../../outer'"),
        )
        .file("one/src/lib.rs", "")
        .file("two/Cargo.toml", &two(""))
        .file("two/src/lib.rs", "")
        .build();

    let usual = build(&p, "build", false);
    let before = build(&p, "build", true);
    // Crates from elsewhere have the ids that they always have.
    assert_eq!(ids(&usual, "outer"), ids(&before, "outer"));
    assert_eq!(ids(&usual, "bar"), ids(&before, "bar"));

    outer.change_file("Cargo.toml", &leaf("'x'").replace("leaf", "outer"));
    let path = build(&p, "build", true);
    assert_ne!(ids(&before, "outer"), ids(&path, "outer"));
    assert_ne!(ids(&before, "one"), ids(&path, "one"));
    assert_eq!(ids(&before, "two"), ids(&path, "two"));
    assert_eq!(ids(&before, "app"), ids(&path, "app"));

    p.change_file("two/Cargo.toml", &two(", features = ['x']"));
    let registry = build(&p, "build", true);
    assert_ne!(ids(&path, "bar"), ids(&registry, "bar"));
    assert_ne!(ids(&path, "two"), ids(&registry, "two"));
    assert_eq!(ids(&path, "one"), ids(&registry, "one"));
    assert_eq!(ids(&path, "app"), ids(&registry, "app"));
}

#[cargo_test]
fn tests_in_the_build_count() {
    let p = chain();
    let usual = build(&p, "check -p app", false);
    let usual_tests = build(&p, "check -p app --tests", false);
    let stable = build(&p, "check -p app", true);
    let stable_tests = build(&p, "check -p app --tests", true);
    for krate in ["mid", "leaf"] {
        assert_eq!(ids(&usual, krate), ids(&usual_tests, krate), "{krate}");
        assert_ne!(ids(&stable, krate), ids(&stable_tests, krate), "{krate}");
    }
}

/// `app` needs `shared` twice: for itself with a plain `leaf`, and for its build script with a
/// `leaf` that has the feature `x`. Nothing else tells the two apart.
///
/// `other` needs it only once, through `mid`, which `app` needs, too.
fn collision() -> Project {
    project()
        .file(
            "Cargo.toml",
            r#"
                [workspace]
                members = ["app", "other", "mid", "shared", "leaf"]
                resolver = "2"

                [profile.dev]
                debug = 0
            "#,
        )
        .file(
            "app/Cargo.toml",
            &format!(
                "{}\n{}",
                member("app", "mid.path = '../mid'\nshared.path = '../shared'"),
                r#"
                    [build-dependencies]
                    shared.path = "../shared"
                    leaf = { path = "../leaf", features = ["x"] }
                "#
            ),
        )
        .file(
            "app/build.rs",
            r#"fn main() { println!("cargo::rustc-env=SCRIPT={}", shared::name()); }"#,
        )
        .file(
            "app/src/main.rs",
            r#"fn main() { println!("{} {} {}", env!("SCRIPT"), shared::name(), mid::name()); }"#,
        )
        .file("other/Cargo.toml", &member("other", "mid.path = '../mid'"))
        .file(
            "other/src/main.rs",
            r#"fn main() { println!("{}", mid::name()); }"#,
        )
        .file(
            "mid/Cargo.toml",
            &member("mid", "shared.path = '../shared'"),
        )
        .file(
            "mid/src/lib.rs",
            "pub fn name() -> &'static str { shared::name() }",
        )
        .file(
            "shared/Cargo.toml",
            &member("shared", "leaf.path = '../leaf'"),
        )
        .file(
            "shared/src/lib.rs",
            "pub fn name() -> &'static str { leaf::name() }",
        )
        .file("leaf/Cargo.toml", &leaf(""))
        .file(
            "leaf/src/lib.rs",
            r#"pub fn name() -> &'static str { if cfg!(feature = "x") { "x" } else { "plain" } }"#,
        )
        .build()
}

#[cargo_test]
fn units_with_the_same_id_keep_the_usual_one() {
    let p = collision();
    let usual = build(&p, "build -p app", false);
    let stable = build(&p, "build -p app", true);

    let shared = ids(&stable, "shared");
    assert_eq!(shared.len(), 2);
    assert_ne!(shared[0], shared[1]);
    assert_eq!(shared, ids(&usual, "shared"));
    // All others still have stable ones.
    assert_eq!(ids(&stable, "leaf").len(), 2);
    for id in ids(&usual, "leaf") {
        assert!(!ids(&stable, "leaf").contains(&id));
    }
    assert_ne!(ids(&stable, "mid"), ids(&usual, "mid"));

    p.cargo("run -p app")
        .env(VARIABLE, "1")
        .with_stdout_data(str![[r#"
x plain plain

"#]])
        .run();
}

/// In the builds of `app`, `shared` has its usual id, in those of `other` a stable one. `mid` has
/// the same in both, so it must notice that it was built with the other `shared`.
#[cargo_test]
fn id_of_a_dependency_changes_between_builds() {
    let p = collision();
    for _ in 0..3 {
        p.cargo("run -p app")
            .env(VARIABLE, "1")
            .with_stdout_data(str![[r#"
x plain plain

"#]])
            .run();
        p.cargo("run -p other")
            .env(VARIABLE, "1")
            .with_stdout_data(str![[r#"
plain

"#]])
            .run();
    }
}

#[cargo_test]
fn changes_are_still_seen() {
    let p = chain();
    p.cargo("build").env(VARIABLE, "1").run();
    p.cargo("build -v")
        .env(VARIABLE, "1")
        .with_stderr_data(
            str![[r#"
[FRESH] leaf v0.1.0 ([ROOT]/foo/leaf)
[FRESH] mid v0.1.0 ([ROOT]/foo/mid)
[FRESH] app v0.1.0 ([ROOT]/foo/app)
[FINISHED] `dev` profile [unoptimized + debuginfo] target(s) in [ELAPSED]s

"#]]
            .unordered(),
        )
        .run();

    // The ids of `app` and `mid` stay the same, but they were built with another `leaf`.
    p.change_file("leaf/Cargo.toml", &leaf("'x'"));
    p.cargo("build")
        .env(VARIABLE, "1")
        .with_stderr_data(str![[r#"
[COMPILING] leaf v0.1.0 ([ROOT]/foo/leaf)
[COMPILING] mid v0.1.0 ([ROOT]/foo/mid)
[COMPILING] app v0.1.0 ([ROOT]/foo/app)
[FINISHED] `dev` profile [unoptimized + debuginfo] target(s) in [ELAPSED]s

"#]])
        .run();
}

#[cargo_test]
fn build_scripts_have_their_own_directories() {
    let script = r#"
        fn main() {
            let name = std::env::var("CARGO_PKG_NAME").unwrap();
            let file = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("name");
            std::fs::write(file, name).unwrap();
        }
    "#;
    let library = r#"pub const NAME: &str = include_str!(concat!(env!("OUT_DIR"), "/name"));"#;
    let p = project()
        .file(
            "Cargo.toml",
            r#"
                [workspace]
                members = ["app", "one", "two"]
                resolver = "2"
            "#,
        )
        .file(
            "app/Cargo.toml",
            &member("app", "one.path = '../one'\ntwo.path = '../two'"),
        )
        .file(
            "app/src/main.rs",
            r#"fn main() { println!("{} {}", one::NAME, two::NAME); }"#,
        )
        .file("one/Cargo.toml", &basic_manifest("one", "0.1.0"))
        .file("one/build.rs", script)
        .file("one/src/lib.rs", library)
        .file("two/Cargo.toml", &basic_manifest("two", "0.1.0"))
        .file("two/build.rs", script)
        .file("two/src/lib.rs", library)
        .build();
    p.cargo("run")
        .env(VARIABLE, "1")
        .with_stdout_data(str![[r#"
one two

"#]])
        .run();
}
