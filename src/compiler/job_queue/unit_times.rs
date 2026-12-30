//! How long units took in earlier builds (`-Zcritical-path`).
//!
//! Cargo starts the unit first that the rest of the build has to wait for longest. For that it
//! needs to know how long units take. The times are kept in Cargo's home directory for the name,
//! version and kind of a unit, so they also help after `cargo clean`, in another checkout, and in
//! other projects with the same dependencies. They only change the order, never the result, so
//! nothing here is an error: a file that is missing or damaged means that there are no times.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use cargo_util::paths;
use tracing::debug;

use super::{Artifact, Freshness, JobId};
use crate::compiler::{BuildContext, CompileMode, Unit};
use crate::util::data_structures::{HashMap, HashSet};
use crate::util::hex::hash_u64;
use crate::workspace::TargetKind;

/// More are not kept; the oldest go first.
const MOST: usize = 20_000;
/// Bytes. A larger file is not ours.
const LARGEST: u64 = 10_000_000;

/// Milliseconds from the start of a unit.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Times {
    /// Until dependents that only need metadata can start.
    metadata: u32,
    all: u32,
}

struct Running {
    /// Its own keys, not those that only help while there is no time.
    keys: [u64; 2],
    start: Instant,
    metadata: Option<u32>,
}

impl Running {
    fn elapsed(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }
}

pub struct UnitTimes {
    enabled: bool,
    file: Option<PathBuf>,
    known: HashMap<u64, Times>,
    keys: HashMap<Unit, [u64; 4]>,
    running: HashMap<JobId, Running>,
    new: Vec<(u64, Times)>,
}

impl UnitTimes {
    /// Without `-Zcritical-path`, this does nothing.
    pub fn new(bcx: &BuildContext<'_, '_>) -> UnitTimes {
        let enabled = bcx.gctx.cli_unstable().critical_path;
        let file = enabled
            .then(|| bcx.gctx.home().as_path_unlocked().join(".unit-times"))
            .filter(|file| match fs::metadata(file) {
                // Reading a pipe or a device could take forever.
                Ok(metadata) => metadata.is_file() && metadata.len() < LARGEST,
                Err(_) => !file.is_symlink(),
            });
        UnitTimes {
            enabled,
            known: file.as_deref().map(read).into_iter().flatten().collect(),
            file,
            keys: HashMap::default(),
            running: HashMap::default(),
            new: Vec::new(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn add(&mut self, unit: &Unit, freshness: &Freshness) {
        let Freshness::Dirty(reason) = freshness else {
            return;
        };
        if !self.enabled {
            return;
        }
        let key = |version: &str, again: bool| {
            hash_u64((
                unit.pkg.name(),
                version,
                unit.target.description_named(),
                format!("{:?}", unit.mode),
                unit.profile.opt_level,
                again,
            ))
        };
        // Another build in the same directory is often much shorter: only a few functions have
        // changed, or make finds its old files.
        let (version, again) = (unit.pkg.version().to_string(), !reason.is_fresh_build());
        let keys = [
            key(&version, again),
            key("any", again),
            key(&version, false),
            key("any", false),
        ];
        self.keys.insert(unit.clone(), keys);
    }

    /// The expected time until this unit has produced `artifact`.
    pub fn expected(&self, unit: &Unit, artifact: &Artifact) -> usize {
        let Some(keys) = self.keys.get(unit) else {
            return 0; // it is fresh
        };
        let known = keys.iter().find_map(|key| self.known.get(key));
        let times = known.copied().unwrap_or_else(|| guess(unit));
        match artifact {
            Artifact::Metadata => times.metadata as usize,
            Artifact::All => times.all as usize,
        }
    }

    pub fn start(&mut self, id: JobId, unit: &Unit) {
        if let Some(&[key, any, ..]) = self.keys.get(unit) {
            let running = Running {
                keys: [key, any],
                start: Instant::now(),
                metadata: None,
            };
            self.running.insert(id, running);
        }
    }

    pub fn finish(&mut self, id: JobId, artifact: Artifact) {
        match artifact {
            Artifact::Metadata => {
                if let Some(running) = self.running.get_mut(&id) {
                    let elapsed = running.elapsed();
                    running.metadata.get_or_insert(elapsed);
                }
            }
            Artifact::All => {
                if let Some(running) = self.running.remove(&id) {
                    let all = running.elapsed();
                    let metadata = running.metadata.unwrap_or(all).min(all);
                    let times = Times { metadata, all };
                    self.new.extend(running.keys.map(|key| (key, times)));
                }
            }
        }
    }

    pub fn save(&self) {
        let Some(file) = self.file.as_ref().filter(|_| !self.new.is_empty()) else {
            return;
        };
        // Another Cargo may have written the file since this one has read it.
        if let Err(error) = paths::write_atomic(file, merge(&self.new, read(file))) {
            debug!("the times of the units are not kept: {error:?}");
        }
    }
}

/// The text of the file with the `new` times, whose last ones are the newest, before the `old`.
fn merge(new: &[(u64, Times)], old: Vec<(u64, Times)>) -> String {
    let mut seen = HashSet::default();
    (new.iter().rev().copied())
        .chain(old)
        .filter(|(key, _)| seen.insert(*key))
        .take(MOST)
        .map(|(key, times)| format!("{key:016x} {} {}\n", times.metadata, times.all))
        .collect()
}

/// The newest first.
fn read(file: &Path) -> Vec<(u64, Times)> {
    parse(&fs::read_to_string(file).unwrap_or_default())
}

fn parse(text: &str) -> Vec<(u64, Times)> {
    let line = |line: &str| {
        let (key, times) = line.split_once(' ')?;
        let (metadata, all) = times.split_once(' ')?;
        let times = Times {
            metadata: metadata.parse().ok()?,
            all: all.parse().ok()?,
        };
        Some((u64::from_str_radix(key, 16).ok()?, times))
    };
    text.lines().filter_map(line).collect()
}

/// For a unit that was never built here.
fn guess(unit: &Unit) -> Times {
    let (metadata, all) = match unit.mode {
        // With `links`, it probably compiles a C library. Too early is cheap if it does not, too
        // late is expensive if it does.
        CompileMode::RunCustomBuild if unit.pkg.manifest().links().is_some() => (20_000, 20_000),
        CompileMode::RunCustomBuild => (100, 100),
        _ if matches!(unit.target.kind(), TargetKind::CustomBuild) => (300, 300),
        _ => (500, 1000),
    };
    Times { metadata, all }
}

#[cfg(test)]
mod tests {
    use super::{MOST, Times, merge, parse};

    const TIMES: Times = Times {
        metadata: 3,
        all: 7,
    };

    #[test]
    fn damaged_lines_are_left_out() {
        assert_eq!(
            parse("000000000000000a 3 7\nxyz 3 7\n0b 3\n\n0c 3 -7\n000000000000000d 3 7"),
            vec![(10, TIMES), (13, TIMES)]
        );
        assert_eq!(parse(""), vec![]);
    }

    #[test]
    fn newest_times_win() {
        let newer = Times {
            metadata: 4,
            all: 8,
        };
        let text = merge(
            &[(1, TIMES), (2, TIMES), (1, newer)],
            vec![(2, newer), (3, TIMES)],
        );
        assert_eq!(parse(&text), vec![(1, newer), (2, TIMES), (3, TIMES)]);
    }

    #[test]
    fn oldest_times_go_first() {
        let old = (0..MOST as u64).map(|key| (key, TIMES)).collect();
        let kept = parse(&merge(&[(u64::MAX, TIMES)], old));
        assert_eq!(kept.len(), MOST);
        assert_eq!(kept[0], (u64::MAX, TIMES));
        assert_eq!(kept[MOST - 1], (MOST as u64 - 2, TIMES));
    }
}
