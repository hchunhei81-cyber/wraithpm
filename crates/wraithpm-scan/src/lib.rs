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

pub fn partition_duplicates(
    mut instances: Vec<PackageInstance>,
) -> (Option<PackageInstance>, Vec<PackageInstance>) {
    instances.sort_by(compare_instances);
    let mut iter = instances.into_iter();
    let keep = iter.next();
    let removable: Vec<PackageInstance> = iter.collect();
    (keep, removable)
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanRoot {
    pub ecosystem: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct FoundPackage {
    pub ecosystem: String,
    pub name: String,
    pub version: Option<String>,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateGroup {
    pub name: String,
    pub instances: Vec<FoundPackage>,
}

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

fn parse_name_version(dir: &str) -> Option<(String, Option<String>)> {
    let mut split_idx: Option<usize> = None;
    let mut segment_start = 0;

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = env_temp_root().join(format!("wpm_scan_test_{label}_{nanos}"));
        fs::create_dir_all(&dir).expect("failed to create temp test dir");
        dir
    }

    fn env_temp_root() -> PathBuf {
        std::env::var_os("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"))
    }

    #[test]
    fn parses_hyphenated_package_versions() {
        assert_eq!(
            parse_name_version("ripgrep-14.1.0"),
            Some(("ripgrep".to_string(), Some("14.1.0".to_string())))
        );
        assert_eq!(
            parse_name_version("my-cool-tool-2.3.4-rc1"),
            Some(("my-cool-tool".to_string(), Some("2.3.4-rc1".to_string())))
        );
        assert_eq!(parse_name_version("noversion"), None);
    }

    #[test]
    fn partitions_latest_and_older_instances() {
        let items = vec![
            PackageInstance {
                version: Some("0.8.4".to_string()),
                path: PathBuf::from("/tmp/aes-0.8.4"),
                size_bytes: 100,
            },
            PackageInstance {
                version: Some("0.10.0".to_string()),
                path: PathBuf::from("/tmp/aes-0.10.0"),
                size_bytes: 200,
            },
            PackageInstance {
                version: Some("0.9.4".to_string()),
                path: PathBuf::from("/tmp/aes-0.9.4"),
                size_bytes: 150,
            },
        ];

        let (keep, removable) = partition_duplicates(items);
        assert_eq!(keep.and_then(|k| k.version).as_deref(), Some("0.10.0"));
        assert_eq!(removable.len(), 2);
        let versions: Vec<Option<String>> = removable.into_iter().map(|r| r.version).collect();
        assert_eq!(
            versions,
            vec![Some("0.9.4".to_string()), Some("0.8.4".to_string())]
        );
    }

    #[test]
    fn scans_and_groups_duplicates_with_size() {
        let root = temp_dir("scan");
        let p1 = root.join("demo-1.0.0");
        let p2 = root.join("demo-1.2.0");
        let p3 = root.join("single-0.1.0");
        fs::create_dir_all(&p1).unwrap();
        fs::create_dir_all(&p2).unwrap();
        fs::create_dir_all(&p3).unwrap();
        fs::write(p1.join("a.txt"), b"12345").unwrap();
        fs::write(p2.join("b.txt"), b"1234567890").unwrap();

        let roots = vec![ScanRoot {
            ecosystem: "cargo".to_string(),
            path: root.clone(),
        }];
        let found = scan_roots(&roots);
        let dupes = find_duplicates(&found);

        assert_eq!(dupes.len(), 1);
        assert_eq!(dupes[0].name, "demo");
        assert_eq!(dupes[0].instances.len(), 2);
        assert_eq!(dir_size(&p1), 5);
        assert_eq!(dir_size(&p2), 10);

        let _ = fs::remove_dir_all(&root);
    }
}
