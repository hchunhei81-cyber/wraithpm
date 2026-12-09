use jwalk::WalkDir;
use rayon::prelude::*;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct PackageInstance {
    pub version: Option<String>,
    pub path: PathBuf,
    pub size_bytes: u64,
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
    pub ecosystem: String,
    pub name: String,
    pub instances: Vec<FoundPackage>,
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
    let removable = iter.collect();
    (keep, removable)
}

fn parse_name_version(dir: &str) -> Option<(String, Option<String>)> {
    let mut split_idx = None;
    let mut offset = 0;

    for (idx, part) in dir.split('-').enumerate() {
        let has_version_shape = idx > 0
            && part.as_bytes().first().is_some_and(|b| b.is_ascii_digit())
            && part.contains('.');
        if has_version_shape {
            split_idx = Some(offset);
        }
        offset += part.len() + 1;
    }

    let idx = split_idx?;
    if idx == 0 || idx > dir.len() {
        return None;
    }

    let name = dir[..idx - 1].trim();
    let version = dir[idx..].trim();
    if name.is_empty() || version.is_empty() {
        return None;
    }

    Some((name.to_string(), Some(version.to_string())))
}

fn scan_one(root: &ScanRoot) -> Vec<FoundPackage> {
    if !root.path.exists() {
        return Vec::new();
    }

    WalkDir::new(&root.path)
        .follow_links(false)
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

pub fn scan_roots(roots: &[ScanRoot]) -> Vec<FoundPackage> {
    roots.par_iter().flat_map(scan_one).collect()
}

pub fn find_duplicates(pkgs: &[FoundPackage]) -> Vec<DuplicateGroup> {
    let mut grouped: HashMap<(&str, &str), Vec<FoundPackage>> = HashMap::new();
    for pkg in pkgs {
        grouped
            .entry((pkg.ecosystem.as_str(), pkg.name.as_str()))
            .or_default()
            .push(pkg.clone());
    }

    let mut groups: Vec<DuplicateGroup> = grouped
        .into_iter()
        .filter(|(_, instances)| instances.len() > 1)
        .map(|((ecosystem, name), instances)| DuplicateGroup {
            ecosystem: ecosystem.to_string(),
            name: name.to_string(),
            instances,
        })
        .collect();

    groups.sort_by(|a, b| {
        a.ecosystem
            .cmp(&b.ecosystem)
            .then_with(|| a.name.cmp(&b.name))
    });
    groups
}

pub fn dir_size(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }

    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| entry.metadata().ok().map(|m| m.len()))
        .fold(0u64, u64::saturating_add)
}

pub fn filter_duplicates_by_name(
    groups: &[DuplicateGroup],
    filter: Option<&str>,
) -> Vec<DuplicateGroup> {
    let Some(raw) = filter.map(str::trim).filter(|s| !s.is_empty()) else {
        return groups.to_vec();
    };
    let needle = raw.to_ascii_lowercase();
    groups
        .iter()
        .filter(|g| g.name.to_ascii_lowercase().contains(&needle))
        .cloned()
        .collect()
}

pub fn filter_duplicates_by_ecosystem(
    groups: &[DuplicateGroup],
    ecosystem: Option<&str>,
) -> Vec<DuplicateGroup> {
    let Some(raw) = ecosystem.map(str::trim).filter(|s| !s.is_empty()) else {
        return groups.to_vec();
    };
    groups
        .iter()
        .filter(|g| g.ecosystem.eq_ignore_ascii_case(raw))
        .cloned()
        .collect()
}

pub fn format_human_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GiB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MiB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KiB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::var_os("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let dir = base.join(format!("wpm_scan_{label}_{nanos}_{seq}"));
        fs::create_dir_all(&dir).expect("failed to create temp test dir");
        dir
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

    #[test]
    fn filters_duplicates_and_formats_bytes() {
        let groups = vec![
            DuplicateGroup {
                ecosystem: "cargo".to_string(),
                name: "ripgrep".to_string(),
                instances: vec![],
            },
            DuplicateGroup {
                ecosystem: "npm".to_string(),
                name: "fd-find".to_string(),
                instances: vec![],
            },
        ];
        let filtered = filter_duplicates_by_name(&groups, Some("RIP"));
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].ecosystem, "cargo");
        assert_eq!(filtered[0].name, "ripgrep");
        let by_eco = filter_duplicates_by_ecosystem(&groups, Some("CARGO"));
        assert_eq!(by_eco.len(), 1);
        assert!(filter_duplicates_by_ecosystem(&groups, Some("pip")).is_empty());
        assert_eq!(format_human_bytes(512), "512 B");
        assert_eq!(format_human_bytes(2048), "2.00 KiB");
    }
}
