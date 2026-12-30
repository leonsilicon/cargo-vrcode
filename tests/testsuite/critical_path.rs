//! Tests for `-Zcritical-path`.

use crate::prelude::*;
use cargo_test_support::{paths, project, str};

#[cargo_test]
fn times_are_kept_for_the_next_build() {
    let p = project()
        .file("src/main.rs", "fn main() { foo::foo(); }")
        .file("src/lib.rs", "pub fn foo() {}")
        .file("build.rs", "fn main() {}")
        .build();
    let file = paths::cargo_home().join(".unit-times");
    let build = |flag: &str| {
        p.cargo("build")
            .arg(flag)
            .masquerade_as_nightly_cargo(&["critical-path"])
            .with_stderr_data(str![[r#"
[COMPILING] foo v0.0.1 ([ROOT]/foo)
[FINISHED] `dev` profile [unoptimized + debuginfo] target(s) in [ELAPSED]s

"#]])
            .run();
        p.build_dir().rm_rf();
    };

    build("-Zno-index-update");
    assert!(!file.exists());

    // The build script, its run, the library and the program, each with its version and without.
    build("-Zcritical-path");
    let times = std::fs::read_to_string(&file).unwrap();
    assert_eq!(times.lines().count(), 8, "{times}");
    for line in times.lines() {
        let [key, metadata, all] = Vec::from_iter(line.split(' '))[..] else {
            panic!("{line}");
        };
        assert_eq!(key.len(), 16);
        let (metadata, all): (u32, u32) = (metadata.parse().unwrap(), all.parse().unwrap());
        assert!(metadata <= all);
    }

    // The same units have the same keys, and nothing that is in the file is an error.
    build("-Zcritical-path");
    let again = std::fs::read_to_string(&file).unwrap();
    assert_eq!(again.lines().count(), 8, "{again}");
    std::fs::write(&file, "not a time\n\n").unwrap();
    build("-Zcritical-path");
    let repaired = std::fs::read_to_string(&file).unwrap();
    assert_eq!(repaired.lines().count(), 8, "{repaired}");
}
