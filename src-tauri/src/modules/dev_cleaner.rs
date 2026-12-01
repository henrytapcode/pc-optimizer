use crate::models::{
    AppError, CleanResult, DevArtifactKind, DevCacheCategory, DevCacheScanResult, StaleDevDir,
    StaleDevScanResult,
};
use crate::modules::cleaner;
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{Instant, SystemTime};

const MAX_STALE_SCAN_DEPTH: usize = 5;
const MAX_DEV_TREE_DEPTH: usize = 64;
const MAX_STALE_RESULTS: usize = 100;
const SECS_PER_DAY: u64 = 86_400;

pub const ALLOWED_DEV_CACHE_IDS: &[&str] = &[
    "npm_cache",
    "pnpm_store",
    "yarn_cache",
    "pip_cache",
    "uv_cache",
    "cargo_cache",
    "nuget_cache",
    "gradle_caches",
];

struct DevCacheRule {
    id: &'static str,
    name: &'static str,
    path_hint: &'static str,
    description: &'static str,
    paths: Vec<PathBuf>,
}

fn push_unique_path(paths: &mut Vec<PathBuf>, candidate: PathBuf) {
    if !paths.iter().any(|existing| existing == &candidate) {
        paths.push(candidate);
    }
}

fn build_dev_cache_rules() -> Vec<DevCacheRule> {
    let local_app_data = dirs::data_local_dir();
    let roaming_app_data = dirs::data_dir();
    let home_dir = dirs::home_dir();

    let mut npm_paths = Vec::new();
    if let Some(dir) = local_app_data.as_ref() {
        push_unique_path(&mut npm_paths, dir.join("npm-cache"));
    }
    if let Some(dir) = roaming_app_data.as_ref() {
        push_unique_path(&mut npm_paths, dir.join("npm-cache"));
    }

    let pnpm_paths = local_app_data
        .as_ref()
        .map(|d| vec![d.join("pnpm").join("store")])
        .unwrap_or_default();

    let yarn_paths = local_app_data
        .as_ref()
        .map(|d| vec![d.join("Yarn").join("Cache")])
        .unwrap_or_default();

    let pip_paths = local_app_data
        .as_ref()
        .map(|d| vec![d.join("pip").join("Cache")])
        .unwrap_or_default();

    let uv_paths = local_app_data
        .as_ref()
        .map(|d| vec![d.join("uv").join("cache")])
        .unwrap_or_default();

    let cargo_paths = home_dir
        .as_ref()
        .map(|h| {
            let reg = h.join(".cargo").join("registry");
            vec![reg.join("cache"), reg.join("src")]
        })
        .unwrap_or_default();

    let nuget_paths = local_app_data
        .as_ref()
        .map(|d| {
            let nuget = d.join("NuGet");
            vec![nuget.join("v3-cache"), nuget.join("plugins-cache")]
        })
        .unwrap_or_default();

    let gradle_paths = home_dir
        .as_ref()
        .map(|h| {
            let caches = h.join(".gradle").join("caches");
            vec![
                caches.join("build-cache-1"),
                caches.join("transforms-3"),
                caches.join("transforms-4"),
            ]
        })
        .unwrap_or_default();

    vec![
        DevCacheRule {
            id: "npm_cache",
            name: "npm Cache",
            path_hint: r"%LocalAppData%\npm-cache",
            description: "Downloaded npm package tarballs and metadata",
            paths: npm_paths,
        },
        DevCacheRule {
            id: "pnpm_store",
            name: "pnpm Store",
            path_hint: r"%LocalAppData%\pnpm\store",
            description: "Content-addressable pnpm package store",
            paths: pnpm_paths,
        },
        DevCacheRule {
            id: "yarn_cache",
            name: "Yarn Cache",
            path_hint: r"%LocalAppData%\Yarn\Cache",
            description: "Cached Yarn package archives",
            paths: yarn_paths,
        },
        DevCacheRule {
            id: "pip_cache",
            name: "pip Cache",
            path_hint: r"%LocalAppData%\pip\Cache",
            description: "Downloaded Python wheels and HTTP cache for pip",
            paths: pip_paths,
        },
        DevCacheRule {
            id: "uv_cache",
            name: "uv Cache",
            path_hint: r"%LocalAppData%\uv\cache",
            description: "Cached Python packages and wheels for uv",
            paths: uv_paths,
        },
        DevCacheRule {
            id: "cargo_cache",
            name: "Cargo Registry Cache",
            path_hint: r"%UserProfile%\.cargo\registry\{cache,src}",
            description: "Downloaded Cargo crate archives and extracted registry sources",
            paths: cargo_paths,
        },
        DevCacheRule {
            id: "nuget_cache",
            name: "NuGet HTTP Cache",
            path_hint: r"%LocalAppData%\NuGet\v3-cache",
            description: "NuGet v3 HTTP and plugin caches",
            paths: nuget_paths,
        },
        DevCacheRule {
            id: "gradle_caches",
            name: "Gradle Build & Transform Caches",
            path_hint: r"%UserProfile%\.gradle\caches\{build-cache-1,transforms-3,transforms-4}",
            description: "Gradle build cache and dependency transform caches",
            paths: gradle_paths,
        },
    ]
}

pub fn scan_dev_caches() -> DevCacheScanResult {
    let mut categories = Vec::new();
    let mut total_bytes = 0u64;
    let mut total_files = 0u64;

    for rule in build_dev_cache_rules() {
        let (size, files) = rule.paths.iter().fold((0u64, 0u64), |(acc_b, acc_f), p| {
            let (b, f) = cleaner::scan_directory_depth(p, &[], MAX_DEV_TREE_DEPTH);
            (acc_b.saturating_add(b), acc_f.saturating_add(f))
        });

        total_bytes = total_bytes.saturating_add(size);
        total_files = total_files.saturating_add(files);

        categories.push(DevCacheCategory {
            id: rule.id.to_string(),
            name: rule.name.to_string(),
            path_hint: rule.path_hint.to_string(),
            size_bytes: size,
            file_count: files,
            description: rule.description.to_string(),
        });
    }

    DevCacheScanResult {
        categories,
        total_bytes,
        total_files,
        scanned_at_ms: cleaner::now_epoch_ms(),
    }
}

fn validate_dev_cache_ids(category_ids: &[String]) -> Result<HashSet<String>, AppError> {
    if category_ids.is_empty() {
        return Err(AppError::invalid_input(
            "Select at least one dev cache category to clean.",
        ));
    }
    let mut selected = HashSet::new();
    for id in category_ids {
        if !ALLOWED_DEV_CACHE_IDS.contains(&id.as_str()) {
            return Err(AppError::invalid_input(format!(
                "Unknown dev cache category ID: {id}"
            )));
        }
        selected.insert(id.clone());
    }
    Ok(selected)
}

pub fn clean_dev_caches(category_ids: &[String]) -> Result<CleanResult, AppError> {
    let selected = validate_dev_cache_ids(category_ids)?;
    let started = Instant::now();

    let mut freed_bytes = 0u64;
    let mut deleted_files = 0u64;
    let mut skipped_files = 0u64;
    let mut requires_elevation_ids = Vec::new();

    for rule in build_dev_cache_rules() {
        if !selected.contains(rule.id) {
            continue;
        }
        let mut rule_denied = false;
        for path in &rule.paths {
            if !path.exists() || cleaner::is_reparse_or_symlink(path) {
                continue;
            }
            let Some(parent) = path.parent() else {
                continue;
            };
            let (b, d, s, denied) = cleaner::clean_directory_tree_and_root(parent, path);
            freed_bytes = freed_bytes.saturating_add(b);
            deleted_files = deleted_files.saturating_add(d);
            skipped_files = skipped_files.saturating_add(s);
            if denied {
                rule_denied = true;
            }
        }
        if rule_denied {
            requires_elevation_ids.push(rule.id.to_string());
        }
    }

    Ok(CleanResult {
        freed_bytes,
        deleted_files,
        skipped_files,
        requires_elevation_ids,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

fn has_unsafe_lexical_input(raw: &str) -> bool {
    raw.is_empty()
        || raw.len() > 260
        || raw.starts_with(r"\\")
        || raw.starts_with("//")
        || raw.chars().any(|c| c == '\0' || c.is_control())
        || Path::new(raw)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
}

fn is_bare_drive_root(path: &Path) -> bool {
    let mut comps = path.components();
    matches!(
        (comps.next(), comps.next(), comps.next()),
        (Some(Component::Prefix(_)), Some(Component::RootDir), None)
            | (Some(Component::Prefix(_)), None, None)
            | (Some(Component::RootDir), None, None)
    )
}

fn is_system_root(path: &Path) -> bool {
    let win_dir = cleaner::windows_dir_path();
    if let Some(clean_win) = cleaner::strip_verbatim_and_reject_unc(&win_dir) {
        if path.starts_with(&clean_win) {
            return true;
        }
    }

    for comp in path.components() {
        if let Component::Normal(seg) = comp {
            let lower = seg.to_string_lossy().to_ascii_lowercase();
            return matches!(
                lower.as_str(),
                "windows" | "program files" | "program files (x86)" | "programdata"
            );
        }
    }
    false
}

fn validate_project_root(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if has_unsafe_lexical_input(trimmed) {
        return None;
    }

    let trimmed_no_sep = trimmed.trim_end_matches(['\\', '/']);
    if trimmed_no_sep.len() == 2 && trimmed_no_sep.as_bytes()[1] == b':' {
        return None;
    }

    let raw_path = Path::new(trimmed);
    if is_bare_drive_root(raw_path) || cleaner::is_reparse_or_symlink(raw_path) {
        return None;
    }

    let canon = fs::canonicalize(raw_path).ok()?;
    let clean_canon = cleaner::strip_verbatim_and_reject_unc(&canon)?;
    if !clean_canon.is_dir()
        || cleaner::is_reparse_or_symlink(&clean_canon)
        || is_bare_drive_root(&clean_canon)
        || is_system_root(&clean_canon)
    {
        return None;
    }

    Some(clean_canon)
}

fn compute_age_days(marker_path: &Path, dir_path: &Path) -> u64 {
    let mtime = fs::symlink_metadata(marker_path)
        .and_then(|m| m.modified())
        .or_else(|_| fs::symlink_metadata(dir_path).and_then(|m| m.modified()));

    match mtime {
        Ok(modified) => SystemTime::now()
            .duration_since(modified)
            .map(|d| d.as_secs() / SECS_PER_DAY)
            .unwrap_or(0),
        Err(_) => 0,
    }
}

fn detect_dev_artifact(parent: &Path, dir_name: &str) -> Option<(DevArtifactKind, PathBuf)> {
    match dir_name {
        "node_modules" => {
            let marker = parent.join("package.json");
            if marker.is_file() && !cleaner::is_reparse_or_symlink(&marker) {
                Some((DevArtifactKind::NodeModules, marker))
            } else {
                None
            }
        }
        "target" => {
            let marker = parent.join("Cargo.toml");
            if marker.is_file() && !cleaner::is_reparse_or_symlink(&marker) {
                Some((DevArtifactKind::Target, marker))
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn scan_stale_dev_dirs(
    project_roots: &[String],
    stale_days_threshold: u16,
) -> StaleDevScanResult {
    let threshold_days = u64::from(stale_days_threshold.clamp(7, 365));
    let mut valid_roots = Vec::new();
    let mut seen_roots = HashSet::new();
    let mut skipped_roots = Vec::new();

    for raw in project_roots {
        if let Some(canon_root) = validate_project_root(raw) {
            let key = canon_root.to_string_lossy().to_ascii_lowercase();
            if seen_roots.insert(key) {
                valid_roots.push(canon_root);
            }
        } else {
            skipped_roots.push(raw.clone());
        }
    }

    let roots_scanned = valid_roots.len() as u32;
    let mut items = Vec::new();

    for root in &valid_roots {
        let mut stack: Vec<(PathBuf, usize)> = vec![(root.clone(), 0)];
        while let Some((dir, depth)) = stack.pop() {
            if depth >= MAX_STALE_SCAN_DEPTH || cleaner::has_reparse_in_lineage(root, &dir) {
                continue;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if cleaner::is_reparse_or_symlink(&path) {
                    continue;
                }
                let Ok(meta) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if !meta.is_dir() {
                    continue;
                }
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str == ".git" {
                    continue;
                }
                if name_str == "node_modules" || name_str == "target" {
                    if let Some((kind, marker)) = detect_dev_artifact(&dir, &name_str) {
                        let age_days = compute_age_days(&marker, &path);
                        if age_days >= threshold_days {
                            let (size_bytes, file_count) =
                                cleaner::scan_directory_depth(&path, &[], MAX_DEV_TREE_DEPTH);
                            let project_name = dir
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("unknown")
                                .to_string();
                            items.push(StaleDevDir {
                                path: path.to_string_lossy().to_string(),
                                project_name,
                                kind,
                                size_bytes,
                                file_count,
                                age_days,
                            });
                        }
                    }
                    // Never descend into node_modules or target.
                    continue;
                }

                stack.push((path, depth + 1));
            }
        }
    }

    items.sort_by_key(|item| std::cmp::Reverse(item.size_bytes));
    items.truncate(MAX_STALE_RESULTS);
    let total_bytes = items.iter().fold(0u64, |acc, item| acc.saturating_add(item.size_bytes));

    StaleDevScanResult {
        items,
        total_bytes,
        roots_scanned,
        skipped_roots,
        scanned_at_ms: cleaner::now_epoch_ms(),
    }
}

pub fn clean_stale_dev_dirs(
    project_roots: &[String],
    paths: &[String],
) -> Result<CleanResult, AppError> {
    if paths.is_empty() {
        return Err(AppError::invalid_input(
            "Select at least one stale directory to clean.",
        ));
    }

    let valid_roots: Vec<PathBuf> = project_roots
        .iter()
        .filter_map(|raw| validate_project_root(raw))
        .collect();
    if valid_roots.is_empty() {
        return Err(AppError::invalid_input(
            "No valid project roots are configured.",
        ));
    }

    let mut lexical_root_keys: HashSet<String> = valid_roots
        .iter()
        .map(|r| {
            r.to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_ascii_lowercase()
        })
        .collect();
    for raw_root in project_roots {
        let trimmed = raw_root.trim().trim_end_matches(['\\', '/']);
        if !trimmed.is_empty() && !has_unsafe_lexical_input(trimmed) {
            lexical_root_keys.insert(trimmed.to_ascii_lowercase());
        }
    }

    let mut targets: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut seen_targets = HashSet::new();

    for raw in paths {
        let trimmed = raw.trim();
        if has_unsafe_lexical_input(trimmed) {
            return Err(AppError::invalid_input(format!(
                "Invalid target path: {trimmed}"
            )));
        }
        let raw_path = Path::new(trimmed);
        // Verify every lexical ancestor up to a configured root BEFORE canonicalize()
        // so intermediate NTFS junctions cannot silently resolve to another project.
        let mut matched_lexical_root = false;
        for anc in raw_path.ancestors() {
            if anc.parent().is_none() {
                break;
            }
            if cleaner::is_reparse_or_symlink(anc) {
                return Err(AppError::access_denied(format!(
                    "Reparse point detected in path lineage: {trimmed}"
                )));
            }
            let anc_key = anc
                .to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_ascii_lowercase();
            if anc != raw_path && lexical_root_keys.contains(&anc_key) {
                matched_lexical_root = true;
                break;
            }
        }
        if !matched_lexical_root {
            return Err(AppError::access_denied(format!(
                "Target path is outside configured project roots: {trimmed}"
            )));
        }

        let canon = fs::canonicalize(raw_path).map_err(|e| {
            AppError::io_error(format!("Failed to resolve target path '{trimmed}': {e}"))
        })?;
        let canon_target = cleaner::strip_verbatim_and_reject_unc(&canon).ok_or_else(|| {
            AppError::invalid_input(format!("Unsupported UNC target path: {trimmed}"))
        })?;
        if !canon_target.is_dir() || cleaner::is_reparse_or_symlink(&canon_target) {
            return Err(AppError::invalid_input(format!(
                "Target is not a regular directory: {trimmed}"
            )));
        }

        let matching_root = valid_roots
            .iter()
            .find(|root| canon_target.starts_with(root) && &canon_target != *root)
            .cloned()
            .ok_or_else(|| {
                AppError::access_denied(format!(
                    "Target path is outside configured project roots: {trimmed}"
                ))
            })?;

        let dir_name = canon_target
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AppError::invalid_input("Invalid target directory name."))?;
        let parent = canon_target
            .parent()
            .ok_or_else(|| AppError::invalid_input("Target directory has no parent."))?;
        if detect_dev_artifact(parent, dir_name).is_none() {
            return Err(AppError::invalid_input(format!(
                "Target must be a node_modules (with package.json) or target (with Cargo.toml) directory: {trimmed}"
            )));
        }

        if cleaner::has_reparse_in_lineage(&matching_root, &canon_target) {
            return Err(AppError::access_denied(format!(
                "Reparse point detected in path lineage: {trimmed}"
            )));
        }

        let key = canon_target.to_string_lossy().to_ascii_lowercase();
        if seen_targets.insert(key) {
            targets.push((matching_root, canon_target));
        }
    }

    let started = Instant::now();
    let mut freed_bytes = 0u64;
    let mut deleted_files = 0u64;
    let mut skipped_files = 0u64;
    let mut permission_denied = false;

    for (root, target) in targets {
        let (b, d, s, denied) = cleaner::clean_directory_tree_and_root(&root, &target);
        freed_bytes = freed_bytes.saturating_add(b);
        deleted_files = deleted_files.saturating_add(d);
        skipped_files = skipped_files.saturating_add(s);
        if denied {
            permission_denied = true;
        }
    }

    let requires_elevation_ids = if permission_denied {
        vec!["stale_dev_dirs".to_string()]
    } else {
        Vec::new()
    };

    Ok(CleanResult {
        freed_bytes,
        deleted_files,
        skipped_files,
        requires_elevation_ids,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::time::Duration;

    fn make_temp_dir(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "pc_opt_dev_cleaner_{}_{}",
            name,
            cleaner::now_epoch_ms()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("create temp test dir");
        base
    }

    fn write_old_file(path: &Path, content: &[u8], days_old: u64) {
        let mut f = File::create(path).expect("create file");
        f.write_all(content).expect("write file");
        let past = SystemTime::now() - Duration::from_secs(days_old * SECS_PER_DAY);
        f.set_modified(past).expect("set modified time");
    }

    #[test]
    fn clean_dev_caches_rejects_empty_and_unknown_ids() {
        let empty_err = clean_dev_caches(&[]).expect_err("empty category list must fail");
        assert_eq!(empty_err.code, "INVALID_INPUT");

        let unknown_err = clean_dev_caches(&["not_a_real_cache".to_string()])
            .expect_err("unknown category must fail");
        assert_eq!(unknown_err.code, "INVALID_INPUT");
    }

    #[test]
    fn scan_stale_dev_dirs_rejects_unsafe_project_roots() {
        let unsafe_roots = [
            "".to_string(),
            r"C:\".to_string(),
            r"D:\".to_string(),
            r"C:\Windows".to_string(),
            r"C:\Program Files".to_string(),
            r"\\server\share".to_string(),
            r"C:\Projects\..\Windows".to_string(),
            "bad\0root".to_string(),
        ];

        let result = scan_stale_dev_dirs(&unsafe_roots, 30);
        assert_eq!(result.roots_scanned, 0);
        assert_eq!(result.skipped_roots.len(), unsafe_roots.len());
        assert!(result.items.is_empty());
    }

    #[test]
    fn scan_stale_dev_dirs_requires_sibling_manifest_and_age_threshold() {
        let root = make_temp_dir("stale_scan");

        // Valid stale node_modules with package.json (60 days old)
        let proj_a = root.join("app-a");
        let nm_a = proj_a.join("node_modules");
        fs::create_dir_all(&nm_a).unwrap();
        write_old_file(&proj_a.join("package.json"), b"{}", 60);
        write_old_file(&nm_a.join("index.js"), b"console.log(1);", 60);

        // Orphan node_modules without package.json -> must be ignored
        let proj_b = root.join("app-b");
        let nm_b = proj_b.join("node_modules");
        fs::create_dir_all(&nm_b).unwrap();
        write_old_file(&nm_b.join("orphan.js"), b"orphan", 60);

        // Valid stale target with Cargo.toml (45 days old)
        let proj_c = root.join("rust-c");
        let target_c = proj_c.join("target");
        fs::create_dir_all(&target_c).unwrap();
        write_old_file(&proj_c.join("Cargo.toml"), b"[package]", 45);
        write_old_file(&target_c.join("artifact.bin"), b"12345678", 45);

        // Fresh node_modules with package.json (2 days old) -> below threshold
        let proj_d = root.join("app-d");
        let nm_d = proj_d.join("node_modules");
        fs::create_dir_all(&nm_d).unwrap();
        write_old_file(&proj_d.join("package.json"), b"{}", 2);
        write_old_file(&nm_d.join("fresh.js"), b"fresh", 2);

        let roots = [root.to_string_lossy().to_string()];
        let res = scan_stale_dev_dirs(&roots, 30);
        assert_eq!(res.roots_scanned, 1);
        assert!(res.skipped_roots.is_empty());
        assert_eq!(res.items.len(), 2);

        let kinds: Vec<DevArtifactKind> = res.items.iter().map(|i| i.kind).collect();
        assert!(kinds.contains(&DevArtifactKind::NodeModules));
        assert!(kinds.contains(&DevArtifactKind::Target));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clean_stale_dev_dirs_enforces_root_containment_and_marker() {
        let root = make_temp_dir("clean_allowed");
        let outside = make_temp_dir("clean_outside");

        let valid_proj = root.join("my-app");
        let valid_nm = valid_proj.join("node_modules");
        fs::create_dir_all(&valid_nm).unwrap();
        write_old_file(&valid_proj.join("package.json"), b"{}", 40);
        write_old_file(&valid_nm.join("bundle.js"), b"bundle", 40);

        let orphan_nm = root.join("no-manifest").join("node_modules");
        fs::create_dir_all(&orphan_nm).unwrap();
        write_old_file(&orphan_nm.join("x.js"), b"x", 40);

        let outside_proj = outside.join("other-app");
        let outside_nm = outside_proj.join("node_modules");
        fs::create_dir_all(&outside_nm).unwrap();
        write_old_file(&outside_proj.join("package.json"), b"{}", 40);
        write_old_file(&outside_nm.join("y.js"), b"y", 40);

        let roots = [root.to_string_lossy().to_string()];

        let outside_err =
            clean_stale_dev_dirs(&roots, &[outside_nm.to_string_lossy().to_string()])
                .expect_err("path outside configured root must be rejected");
        assert_eq!(outside_err.code, "ACCESS_DENIED");
        assert!(outside_nm.exists());

        let orphan_err = clean_stale_dev_dirs(&roots, &[orphan_nm.to_string_lossy().to_string()])
            .expect_err("node_modules without package.json must be rejected");
        assert_eq!(orphan_err.code, "INVALID_INPUT");
        assert!(orphan_nm.exists());

        let traversal_err =
            clean_stale_dev_dirs(&roots, &[format!(r"{}\..\other", root.display())])
                .expect_err("parent traversal must be rejected");
        assert_eq!(traversal_err.code, "INVALID_INPUT");

        let clean_res = clean_stale_dev_dirs(&roots, &[valid_nm.to_string_lossy().to_string()])
            .expect("valid node_modules inside configured root should be cleaned");
        assert!(clean_res.deleted_files >= 1);
        assert!(!valid_nm.exists());

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }
}
