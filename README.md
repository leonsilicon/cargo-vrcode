# cargo-vrcode

An unofficial build of [Cargo](https://github.com/rust-lang/cargo) for large workspaces whose compiled crates are cached by
the arguments of rustc. It is Cargo of `nightly-2026-10-01` (`f3865b2a4`) with a few changes, and replaces only the program
`cargo` of that toolchain. It is not maintained or endorsed by the Rust project: please don't report its problems there.

[Releases](https://github.com/leonsilicon/cargo-vrcode/releases) have `cargo-vrcode-aarch64-apple-darwin.tar.gz` for Macs
with Apple silicon, with its SHA-256 and a build provenance (`gh attestation verify <archive> --repo leonsilicon/cargo-vrcode`).

## Only if asked for

Without these, what Cargo builds and all hashes are the same as in the original.

| Flag | Variable | What it does |
| --- | --- | --- |
| `-Zstable-workspace-ids` | `CARGO_VRCODE_STABLE_IDS=1` | [`-C metadata` and `-C extra-filename` of a workspace member don't change with other members.](doc/book/src/reference/unstable.md#stable-workspace-ids) |
| `-Zrust-deps-only` | `CARGO_VRCODE_RUST_DEPS_ONLY=1` | [Dependencies that are Rust and C libraries are only built as Rust libraries.](doc/book/src/reference/unstable.md#rust-deps-only) |
| `-Zcritical-path` | | [What the rest of the build waits for longest starts first, by the times of earlier builds.](doc/book/src/reference/unstable.md#critical-path) |

Flags can also be set in the `[unstable]` table of `.cargo/config.toml`.

## Always

- The program uses mimalloc, and is built with fat LTO and one codegen unit.
- On Unix, it ends without freeing its memory first.
- On Unix, when it replaces a program of more than 10 MB, another thread waits for the kernel to delete the old one.
- On Unix, it resolves the directories of source files once instead of once for each file.
- It sorts the files in `.d` files faster, and doesn't write such a file again if nothing has changed.

## Maintenance

`main` has the commits of rust-lang/cargo up to that of the toolchain, and then ours. Everything is built and tested by
[the workflow `release`](.github/workflows/release.yml), which publishes a release for each tag `v*`. For a new toolchain,
rebase onto its commit (`cargo +nightly-<date> -vV`), and change `TOOLCHAIN`, `CFG_RELEASE` and this file.

Most changes besides the stable ids come from [rustc-brr](https://github.com/eisbaw/rustc-brr) by Mark Ruvald Pedersen
([MIT](LICENSE-RUSTC-BRR)).

What follows is Cargo's own README.

# Cargo

Cargo downloads your Rust project’s dependencies and compiles your project.

**To start using Cargo**, learn more at [The Cargo Book].

**To start developing Cargo itself**, read the [Cargo Contributor Guide].

[The Cargo Book]: https://doc.rust-lang.org/cargo/
[Cargo Contributor Guide]: https://rust-lang.github.io/cargo/contrib/

> The Cargo binary distributed through with Rust is maintained by the Cargo
> team for use by the wider ecosystem.
> For all other uses of this crate (as a binary or library) this is maintained
> by the Cargo team, primarily for use by Cargo and not intended for external
> use (except as a transitive dependency). This crate may make major changes to
> its APIs.


## Compiling from Source

### Requirements

Cargo requires the following tools and packages to build:

* `cargo` and `rustc`
* A C compiler [for your platform](https://github.com/rust-lang/cc-rs#compile-time-requirements)
* `git` (to clone this repository)

**Other requirements:**

The following are optional based on your platform and needs.

* `pkg-config` — This is used to help locate system packages, such as `libssl` headers/libraries. This may not be required in all cases, such as using vendored OpenSSL, or on Windows.
* OpenSSL — Only needed on Unix-like systems and only if the `vendored-openssl` Cargo feature is not used.

  This requires the development headers, which can be obtained from the `libssl-dev` package on Ubuntu or `openssl-devel` with apk or yum or the `openssl` package from Homebrew on macOS.

  If using the `vendored-openssl` Cargo feature, then a static copy of OpenSSL will be built from source instead of using the system OpenSSL.
  This may require additional tools such as `perl` and `make`.

  On macOS, common installation directories from Homebrew, MacPorts, or pkgsrc will be checked. Otherwise it will fall back to `pkg-config`.

  On Windows, the system-provided Schannel will be used instead.

  LibreSSL is also supported.

**Optional system libraries:**

The build will automatically use vendored versions of the following libraries. However, if they are provided by the system and can be found with `pkg-config`, then the system libraries will be used instead:

* [`libcurl`](https://curl.se/libcurl/) — Used for network transfers.
* [`libgit2`](https://libgit2.org/) — Used for fetching git dependencies.
* [`libssh2`](https://www.libssh2.org/) — Used for SSH access to git repositories.
* [`libz`](https://zlib.net/) (AKA zlib) — Used by the above C libraries for data compression. (Rust code uses [`zlib-rs`](https://github.com/trifectatechfoundation/zlib-rs) instead.)

It is recommended to use the vendored versions as they are the versions that are tested to work with Cargo.

### Compiling

First, you'll want to check out this repository

```
git clone https://github.com/rust-lang/cargo.git
cd cargo
```

With `cargo` already installed, you can simply run:

```
cargo build --release
```

## Adding new subcommands to Cargo

Cargo is designed to be extensible with new subcommands without having to modify
Cargo itself. See [the Wiki page][third-party-subcommands] for more details and
a list of known community-developed subcommands.

[third-party-subcommands]: https://github.com/rust-lang/cargo/wiki/Third-party-cargo-subcommands


## Releases

Cargo releases coincide with Rust releases.
High level release notes are available as part of [Rust's release notes][rel].
Detailed release notes are available in the [changelog].

[rel]: https://github.com/rust-lang/rust/blob/master/RELEASES.md
[changelog]: https://doc.rust-lang.org/nightly/cargo/CHANGELOG.html

## Reporting issues

Found a bug? We'd love to know about it!

Please report all issues on the GitHub [issue tracker][issues].

[issues]: https://github.com/rust-lang/cargo/issues

## Contributing

See the **[Cargo Contributor Guide]** for a complete introduction
to contributing to Cargo.

Code documentation: <https://doc.rust-lang.org/nightly/nightly-rustc/cargo/>

## License

Cargo is primarily distributed under the terms of both the MIT license
and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE) and [LICENSE-MIT](LICENSE-MIT) for details.

### Third party software

This product includes software developed by the OpenSSL Project
for use in the OpenSSL Toolkit (https://www.openssl.org/).

In binary form, this product includes software that is licensed under the
terms of the GNU General Public License, version 2, with a linking exception,
which can be obtained from the [upstream repository][1].

See [LICENSE-THIRD-PARTY](LICENSE-THIRD-PARTY) for details.

[1]: https://github.com/libgit2/libgit2

