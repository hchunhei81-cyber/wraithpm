use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;

use std::cmp::Ordering;
use std::fs;

#[derive(Debug, Clone)]
pub struct PackageInstance {
    pub version: Option<String>,
    pub path: PathBuf,
    pub size_bytes: u64,
}

fn parse_version_parts(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

pub fn compare_instances(a: &PackageInstance, b: &PackageInstance) -> Ordering {
    match (&a.version, &b.version) {
        (Some(va), Some(vb)) => {
            let pa = parse_version_parts(va);
            let pb = parse_version_parts(vb);
            pb.cmp(&pa).then_with(|| vb.cmp(va))
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => {
            let ma = fs::metadata(&a.path).and_then(|m| m.modified()).ok();
            let mb = fs::metadata(&b.path).and_then(|m| m.modified()).ok();
            mb.cmp(&ma).then_with(|| a.path.cmp(&b.path))
        }
    }
}

pub fn partition_duplicates(mut instances: Vec<PackageInstance>) -> (Option<PackageInstance>, Vec<PackageInstance>) {
    instances.sort_by(compare_instances);
    let mut iter = instances.into_iter();
    let keep = iter.next();
    let removable: Vec<PackageInstance> = iter.collect();
    (keep, removable)
}
/// A scan root directory for a package ecosystem.
#[derive(Debug, Clone, Serialize)]
pub struct ScanRoot {
    pub ecosystem: String,
    pub path: PathBuf,
}

/// A single package instance discovered during scanning.
#[derive(Debug, Clone, Serialize)]
pub struct FoundPackage {
    pub ecosystem: String,
    pub name: String,
    pub version: Option<String>,
    pub path: PathBuf,
}

/// A group of package instances sharing the same name with multiple occurrences.
#[derive(Debug, Clone, Serialize)]
pub struct DuplicateGroup {
    pub name: String,
    pub instances: Vec<FoundPackage>,
}

/// Scans all roots in parallel using the shared `rayon` thread pool.
pub fn scan_roots(roots: &[ScanRoot]) -> Vec<FoundPackage> {
    roots.par_iter().flat_map(scan_one).collect()
}

fn scan_one(root: &ScanRoot) -> Vec<FoundPackage> {
    if !root.path.exists() {
        return Vec::new();
    }

    jwalk::WalkDir::new(&root.path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_dir())
        .filter_map(|entry| {
            let path = entry.path();
            let dir_name = path.file_name()?.to_str()?;
            let (name, version) = parse_name_version(dir_name)?;
            Some(FoundPackage {
                ecosystem: root.ecosystem.clone(),
                name,
                version,
                path,
            })
        })
        .collect()
}

/// Parses `<name>-<version>` directory names such as `ripgrep-14.1.0` or `foo-1.0.0-beta`.
///
/// Scans right-to-left for the last hyphen-separated segment starting with an ASCII digit
/// that contains a dot, treating it as the start of the version string.
fn parse_name_version(dir: &str) -> Option<(String, Option<String>)> {
    let mut split_idx: Option<usize> = None;
    let mut segment_start = 0;

    // Walk segments left-to-right while tracking byte offsets, then pick the last match.
    for (idx, part) in dir.split('-').enumerate() {
        if idx > 0 {
            let looks_like_version = part
                .as_bytes()
                .first()
                .is_some_and(|b| b.is_ascii_digit())
                && part.contains('.');
            if looks_like_version {
                split_idx = Some(segment_start);
            }
        }
        segment_start += part.len() + 1;
    }

    let idx = split_idx?;
    let name = dir[..idx - 1].to_string();
    if name.is_empty() {
        return None;
    }
    let version = dir[idx..].to_string();
    Some((name, Some(version)))
}

/// Groups packages that appear more than once under the same name.
pub fn find_duplicates(pkgs: &[FoundPackage]) -> Vec<DuplicateGroup> {
    let mut map: HashMap<String, Vec<FoundPackage>> = HashMap::with_capacity(pkgs.len());
    for pkg in pkgs {
        map.entry(pkg.name.clone()).or_default().push(pkg.clone());
    }

    let mut groups: Vec<DuplicateGroup> = map
        .into_iter()
        .filter(|(_, instances)| instances.len() > 1)
        .map(|(name, instances)| DuplicateGroup { name, instances })
        .collect();

    groups.sort_by(|a, b| a.name.cmp(&b.name));
    groups
}

/// Recursively calculates the total size in bytes of files under `path`.
pub fn dir_size(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }

    jwalk::WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| entry.metadata().ok().map(|m| m.len()))
        .fold(0u64, u64::saturating_add)
}

/// Builds default scan roots relative to the user's home directory.
pub fn default_roots(home: &Path) -> Vec<ScanRoot> {
    vec![
        ScanRoot {
            ecosystem: "cargo".into(),
            path: home.join(".cargo/registry/src"),
        },
        ScanRoot {
            ecosystem: "pip".into(),
            path: home.join(".cache/pip"),
        },
    ]
}
