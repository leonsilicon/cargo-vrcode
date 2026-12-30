//! Which units can have a stable id (`-Zstable-workspace-ids`).
//!
//! A stable id leaves out what Cargo usually needs to tell the units of a build apart. If two
//! had the same, one would silently overwrite the files of the other, or rustc would take both
//! for the same crate. So a unit only gets one that nothing else in the build has.

use std::hash::Hash;

use crate::util::data_structures::HashMap;

/// Says for each unit whether its `stable` ids are unique. If not, it has to keep its `full` ones.
///
/// Each unit has two ids, one for its files and one for rustc, and both have to be unique.
/// `others` are the ids of the units that have no stable ones.
pub fn unique<Id: Copy + Eq + Hash>(
    others: &[(Id, Id)],
    stable: &[(Id, Id)],
    full: &[(Id, Id)],
) -> Vec<bool> {
    assert_eq!(stable.len(), full.len());
    let mut unique = vec![true; stable.len()];
    // A full id can also be the stable one of yet another unit, however unlikely that is.
    loop {
        let mut files: HashMap<Id, usize> = HashMap::default();
        let mut crates: HashMap<Id, usize> = HashMap::default();
        let chosen = (0..stable.len()).map(|i| if unique[i] { stable[i] } else { full[i] });
        for (file, krate) in others.iter().copied().chain(chosen) {
            *files.entry(file).or_default() += 1;
            *crates.entry(krate).or_default() += 1;
        }
        let mut changed = false;
        for (unique, (file, krate)) in unique.iter_mut().zip(stable) {
            if *unique && (files[file] > 1 || crates[krate] > 1) {
                *unique = false;
                changed = true;
            }
        }
        if !changed {
            return unique;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::unique;

    #[test]
    fn all_different() {
        let stable = [(1, 11), (2, 12), (3, 13)];
        let full = [(4, 14), (5, 15), (6, 16)];
        assert_eq!(unique(&[(7, 17)], &stable, &full), [true, true, true]);
        assert!(unique(&[(7, 17)], &[], &[]).is_empty());
    }

    #[test]
    fn all_with_the_same_id_keep_the_full_one() {
        let stable = [(1, 11), (2, 12), (1, 11), (1, 11)];
        let full = [(4, 14), (5, 15), (6, 16), (7, 17)];
        assert_eq!(unique(&[], &stable, &full), [false, true, false, false]);
    }

    #[test]
    fn one_of_the_two_ids_is_enough() {
        let full = [(4, 14), (5, 15), (6, 16)];
        let same_files = [(1, 11), (1, 12), (3, 13)];
        assert_eq!(unique(&[], &same_files, &full), [false, false, true]);
        let same_crate = [(1, 11), (2, 11), (3, 13)];
        assert_eq!(unique(&[], &same_crate, &full), [false, false, true]);
    }

    #[test]
    fn units_without_stable_ids_count() {
        let stable = [(1, 11), (2, 12)];
        let full = [(4, 14), (5, 15)];
        assert_eq!(unique(&[(1, 21)], &stable, &full), [false, true]);
        assert_eq!(unique(&[(9, 12)], &stable, &full), [true, false]);
    }

    #[test]
    fn a_full_id_can_take_a_stable_one() {
        // 0 and 1 are the same, so 0 gets (3, 13), which is the stable id of 2.
        let stable = [(1, 11), (1, 11), (3, 13), (4, 14)];
        let full = [(3, 13), (5, 15), (6, 16), (7, 17)];
        assert_eq!(unique(&[], &stable, &full), [false, false, false, true]);
    }
}
