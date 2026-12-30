//! What this fork of Cargo only does if it is asked to.
//!
//! Each has a `-Z` flag, which can also be set in the `[unstable]` table of a configuration
//! file, and an environment variable for wrappers that cannot change the command or the files.

use crate::util::GlobalContext;

fn requested(gctx: &GlobalContext, flag: bool, variable: &str) -> bool {
    flag || matches!(gctx.get_env(variable), Ok("1" | "true"))
}

/// `-Zstable-workspace-ids`: the hashes of workspace members do not depend on other members.
pub fn stable_workspace_ids(gctx: &GlobalContext) -> bool {
    let flag = gctx.cli_unstable().stable_workspace_ids;
    requested(gctx, flag, "CARGO_VRCODE_STABLE_IDS")
}

/// `-Zrust-deps-only`: no C libraries of crates that are only dependencies.
pub fn rust_deps_only(gctx: &GlobalContext) -> bool {
    let flag = gctx.cli_unstable().rust_deps_only;
    requested(gctx, flag, "CARGO_VRCODE_RUST_DEPS_ONLY")
}
