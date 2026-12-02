use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
pub struct CleanTarget {
    pub id: &'static str,
    pub roots: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanEntry {
    pub id: String,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanReport {
    pub freed_bytes: u64,
    pub deleted: u64,
    pub skipped: u64,
}

fn is_safe_root(path: &Path) -> bool {
    if path.as_os_str().is_empty() || path.parent().is_none() {
        return false;
    }
    let raw = path.to_string_lossy();
    let trimmed = raw
        .strip_prefix(r"\\?\")
        .unwrap_or(&raw)
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() <= 2 && trimmed.ends_with(':') {
        return false;
    }
    let blocked_exact = [
        r"c:\windows",
        r"c:\program files",
        r"c:\program files (x86)",
        r"c:\users",
    ];
    if blocked_exact.contains(&trimmed.as_str()) {
        return false;
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let norm_profile = profile
            .trim_end_matches(['\\', '/'])
            .to_ascii_lowercase();
        if !norm_profile.is_empty() && trimmed == norm_profile {
            return false;
        }
    }
    true
}

pub fn default_targets() -> Vec<CleanTarget> {
    let user_temp = std::env::temp_dir();
    let local_app = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default();
    let program_data = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));

    let mut targets = vec![
        CleanTarget {
            id: "user_temp",
            roots: vec![user_temp],
        },
        CleanTarget {
            id: "windows_temp",
            roots: vec![PathBuf::from(r"C:\Windows\Temp")],
        },
        CleanTarget {
            id: "dx_shader",
            roots: if local_app.as_os_str().is_empty() {
                vec![]
            } else {
                vec![local_app.join("D3DSCache")]
            },
        },
        CleanTarget {
            id: "nvidia_shader",
            roots: {
                let mut v = Vec::new();
                if !local_app.as_os_str().is_empty() {
                    v.push(local_app.join(r"NVIDIA\DXCache"));
                    v.push(local_app.join(r"NVIDIA\GLCache"));
                }
                v.push(program_data.join(r"NVIDIA Corporation\NV_Cache"));
                v
            },
        },
        CleanTarget {
            id: "amd_shader",
            roots: if local_app.as_os_str().is_empty() {
                vec![]
            } else {
                vec![
                    local_app.join(r"AMD\DxCache"),
                    local_app.join(r"AMD\DxcCache"),
                    local_app.join(r"AMD\GLCache"),
                    local_app.join(r"AMD\VkCache"),
                ]
            },
        },
        CleanTarget {
            id: "wu_download",
            roots: vec![PathBuf::from(r"C:\Windows\SoftwareDistribution\Download")],
        },
        CleanTarget {
            id: "recycle_bin",
            roots: Vec::new(),
        },
    ];
    for t in &mut targets {
        t.roots.retain(|r| is_safe_root(r));
    }
    targets
}

fn is_reparse_point(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

fn is_allowed_canon(path: &Path, canon_roots: &[PathBuf]) -> bool {
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return false;
    }
    if let Ok(meta) = fs::symlink_metadata(path) {
        if is_reparse_point(&meta) {
            return false;
        }
    } else {
        return false;
    }

    let Ok(canon_path) = fs::canonicalize(path) else {
        return false;
    };

    canon_roots
        .iter()
        .any(|canon_root| canon_path.starts_with(canon_root) && &canon_path != canon_root)
}

pub fn is_allowed(path: &Path, roots: &[PathBuf]) -> bool {
    let canon_roots: Vec<PathBuf> = roots
        .iter()
        .filter(|r| is_safe_root(r))
        .filter_map(|r| fs::canonicalize(r).ok())
        .collect();
    is_allowed_canon(path, &canon_roots)
}

fn scan_dir(dir: &Path, bytes: &mut u64, files: &mut u64) {
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return;
    };
    if is_reparse_point(&meta) || !meta.is_dir() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(m) = fs::symlink_metadata(&path) else {
            continue;
        };
        if is_reparse_point(&m) {
            continue;
        }
        if m.is_dir() {
            scan_dir(&path, bytes, files);
        } else if m.is_file() {
            *bytes = bytes.saturating_add(m.len());
            *files = files.saturating_add(1);
        }
    }
}

fn clean_dir(dir: &Path, canon_roots: &[PathBuf], is_root: bool, report: &mut CleanReport) {
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return;
    };
    if is_reparse_point(&meta) || !meta.is_dir() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(m) = fs::symlink_metadata(&path) else {
            continue;
        };
        if is_reparse_point(&m) || !is_allowed_canon(&path, canon_roots) {
            report.skipped += 1;
            continue;
        }
        if m.is_dir() {
            clean_dir(&path, canon_roots, false, report);
            let _ = fs::remove_dir(&path);
        } else if m.is_file() {
            let size = m.len();
            match fs::remove_file(&path) {
                Ok(()) => {
                    report.deleted += 1;
                    report.freed_bytes = report.freed_bytes.saturating_add(size);
                }
                Err(_) => {
                    report.skipped += 1;
                }
            }
        }
    }
    if !is_root && is_allowed_canon(dir, canon_roots) {
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(windows)]
fn query_recycle_bin() -> (u64, u64) {
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    unsafe {
        let mut info: SHQUERYRBINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
        if SHQueryRecycleBinW(std::ptr::null(), &mut info) == 0 {
            (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64)
        } else {
            (0, 0)
        }
    }
}

#[cfg(not(windows))]
fn query_recycle_bin() -> (u64, u64) {
    (0, 0)
}

#[cfg(windows)]
fn empty_recycle_bin(report: &mut CleanReport) {
    use windows_sys::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };
    let (bytes, items) = query_recycle_bin();
    if items == 0 && bytes == 0 {
        return;
    }
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), flags) };
    if hr == 0 {
        report.freed_bytes = report.freed_bytes.saturating_add(bytes);
        report.deleted = report.deleted.saturating_add(items);
    } else {
        report.skipped = report.skipped.saturating_add(items.max(1));
    }
}

#[cfg(not(windows))]
fn empty_recycle_bin(_report: &mut CleanReport) {}

pub fn scan(targets: &[CleanTarget]) -> Vec<ScanEntry> {
    targets
        .iter()
        .map(|t| {
            if t.id == "recycle_bin" {
                let (bytes, files) = query_recycle_bin();
                ScanEntry {
                    id: t.id.to_string(),
                    bytes,
                    files,
                }
            } else {
                let mut bytes = 0u64;
                let mut files = 0u64;
                for root in &t.roots {
                    if is_safe_root(root) {
                        scan_dir(root, &mut bytes, &mut files);
                    }
                }
                ScanEntry {
                    id: t.id.to_string(),
                    bytes,
                    files,
                }
            }
        })
        .collect()
}

pub fn clean(targets: &[CleanTarget], ids: &[String]) -> CleanReport {
    let mut report = CleanReport::default();
    for t in targets {
        if !ids.iter().any(|id| id == t.id) {
            continue;
        }
        if t.id == "recycle_bin" {
            empty_recycle_bin(&mut report);
        } else {
            let safe_roots: Vec<&PathBuf> =
                t.roots.iter().filter(|r| is_safe_root(r)).collect();
            let canon_roots: Vec<PathBuf> = safe_roots
                .iter()
                .filter_map(|r| fs::canonicalize(r).ok())
                .collect();
            for root in safe_roots {
                clean_dir(root, &canon_roots, true, &mut report);
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "exb-clean-test-{}-{}-{}",
                std::process::id(),
                name,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn clean_removes_files_inside_root_and_preserves_outside_and_root() {
        let tmp = TempDir::new("basic");
        let root = tmp.0.join("cache");
        let nested = root.join("sub");
        let game_dir = tmp.0.join("SteamApps");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&game_dir).unwrap();

        let f1 = root.join("a.tmp");
        let f2 = nested.join("b.tmp");
        let game_file = game_dir.join("game.pak");
        fs::write(&f1, b"12345").unwrap();
        fs::write(&f2, b"67890").unwrap();
        fs::write(&game_file, b"important").unwrap();

        let targets = vec![CleanTarget {
            id: "test_cache",
            roots: vec![root.clone()],
        }];

        let scanned = scan(&targets);
        assert_eq!(scanned[0].bytes, 10);
        assert_eq!(scanned[0].files, 2);

        let rep = clean(&targets, &["test_cache".into()]);
        assert_eq!(rep.deleted, 2);
        assert_eq!(rep.freed_bytes, 10);
        assert!(root.exists());
        assert!(!f1.exists());
        assert!(!f2.exists());
        assert!(game_file.exists());
    }

    #[test]
    fn is_allowed_rejects_parent_traversal_and_outside_paths() {
        let tmp = TempDir::new("traversal");
        let root = tmp.0.join("root");
        let outside = tmp.0.join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let inside = root.join("ok.txt");
        let out_file = outside.join("secret.txt");
        fs::write(&inside, b"ok").unwrap();
        fs::write(&out_file, b"no").unwrap();

        let roots = vec![root.clone()];
        assert!(is_allowed(&inside, &roots));
        assert!(!is_allowed(&root, &roots));
        assert!(!is_allowed(&out_file, &roots));
        assert!(!is_allowed(&root.join("..").join("outside").join("secret.txt"), &roots));
    }

    #[test]
    fn junction_pointing_outside_root_is_never_followed() {
        let tmp = TempDir::new("junction");
        let root = tmp.0.join("root");
        let game_dir = tmp.0.join("GameDir");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&game_dir).unwrap();

        let game_file = game_dir.join("save.dat");
        fs::write(&game_file, b"precious").unwrap();

        let junction = root.join("link_to_game");
        let status = Command::new("cmd")
            .args([
                "/c",
                "mklink",
                "/J",
                &junction.display().to_string(),
                &game_dir.display().to_string(),
            ])
            .status();

        let Ok(st) = status else {
            eprintln!("skipping junction test: cmd /c mklink failed to spawn");
            return;
        };
        if !st.success() {
            eprintln!("skipping junction test: mklink /J returned {st}");
            return;
        }

        let targets = vec![CleanTarget {
            id: "jtest",
            roots: vec![root.clone()],
        }];
        let scanned = scan(&targets);
        assert_eq!(scanned[0].files, 0);

        let rep = clean(&targets, &["jtest".into()]);
        assert_eq!(rep.deleted, 0);
        assert!(game_file.exists(), "game file through junction was deleted!");
    }

    #[test]
    fn cleaner_rejects_drive_root_as_target() {
        assert!(!is_safe_root(Path::new(r"C:\")));
        assert!(!is_safe_root(Path::new(r"D:\")));
        assert!(!is_safe_root(Path::new(r"C:\Windows")));
        assert!(!is_safe_root(Path::new(r"C:\Program Files")));
        assert!(!is_safe_root(Path::new("")));
        assert!(is_safe_root(Path::new(r"C:\Windows\Temp")));
    }
}
