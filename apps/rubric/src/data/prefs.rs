//! App-level preference persistence (config dir, JSON).
//!
//! Preferences such as the colour theme belong to the application, not to a
//! project: they are stored in a small JSON file inside the platform config
//! directory — never inside a `.rubric.json` project file, which is
//! shareable and must not embed machine-local choices.

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::domain::AppPrefs;

use super::DataError;

/// Path of the preferences config file, or `None` when no config directory
/// can be located. Mirrors [`super::recent::recent_config_path`]'s
/// `ProjectDirs` pattern, using the config dir.
///
/// `RUBRIC_PREFS_PATH` overrides the location. The test suite sets it so
/// parallel `cargo test` threads cannot read or write the developer's real
/// config dir (issue #470: a shared `~/.config/rubric/prefs.json` leaked one
/// test's zoom into every other test's fresh `RubricApp`).
pub fn prefs_config_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RUBRIC_PREFS_PATH") {
        return Some(PathBuf::from(p));
    }
    ProjectDirs::from("dev", "Rubric", "Rubric")
        .map(|pd| pd.config_dir().to_path_buf())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .map(|h| h.join(".config").join("rubric"))
        })
        .map(|d| d.join("prefs.json"))
}

/// Load the application preferences. Any error (no config dir, missing file,
/// unreadable or corrupt JSON) yields the defaults — preferences must never
/// block startup.
pub fn load_prefs() -> AppPrefs {
    match prefs_config_path() {
        Some(p) => load_prefs_from(p),
        None => AppPrefs::default(),
    }
}

/// Persist the application preferences to the app config file.
pub fn save_prefs(prefs: &AppPrefs) -> Result<(), DataError> {
    match prefs_config_path() {
        Some(p) => save_prefs_to(p, prefs),
        None => Err(DataError::Path(
            "no config directory available for preferences".into(),
        )),
    }
}

/// Load preferences from an explicit path: missing file or any parse failure
/// yields [`AppPrefs::default`].
pub fn load_prefs_from<P: AsRef<Path>>(path: P) -> AppPrefs {
    let path = path.as_ref();
    let Ok(bytes) = fs::read(path) else {
        return AppPrefs::default();
    };
    let mut prefs: AppPrefs = serde_json::from_slice(&bytes).unwrap_or_default();
    if prefs.sanitise() {
        let _ = save_prefs_to(path, &prefs);
    }
    prefs
}

/// Save preferences to an explicit path as pretty JSON, creating the parent
/// directory when needed. The write is atomic (issue #459): a crash, full disk
/// or write error leaves the previous good prefs file in place instead of a
/// truncated one, using the same temp-sibling + sync + rename path as
/// [`super::store::save_project`].
pub fn save_prefs_to<P: AsRef<Path>>(path: P, prefs: &AppPrefs) -> Result<(), DataError> {
    let p = path.as_ref();
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(prefs)?;
    super::store::write_atomic(p, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        markup::MarkupKind,
        style::{palette, DefaultStyles, MarkupStyle},
        style_preset::StylePresetLibrary,
        MeasureUnit, Theme,
    };
    use std::collections::BTreeMap;

    fn temp_prefs_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "rubric_prefs_test_{}_{}_{:?}",
            std::process::id(),
            tag,
            std::thread::current().id()
        ))
    }

    #[test]
    fn load_prefs_missing_file_yields_default() {
        assert_eq!(
            load_prefs_from("/nonexistent/rubric/prefs.json"),
            AppPrefs::default()
        );
    }

    #[test]
    fn load_prefs_corrupt_file_yields_default() {
        let path = temp_prefs_path("corrupt");
        std::fs::write(&path, b"not json").expect("write");
        assert_eq!(load_prefs_from(&path), AppPrefs::default());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn prefs_roundtrip_through_disk() {
        let path = temp_prefs_path("roundtrip");
        let prefs = AppPrefs {
            theme: Theme::Dark,
            show_markups_list: true,
            show_tool_chest: true,
            show_pages: true,
            zoom: 1.5,
            current_page: 2,
            tool_chest_library: StylePresetLibrary::new(),
            ui_scale: 1.0,
            focus_mode: true,
            show_minimap: false,
            high_contrast: false,
            default_styles: DefaultStyles::default(),
            default_measure_unit: MeasureUnit::Inch,
            tool_chest_max_recents: 12,
            tool_group_open: std::collections::BTreeMap::new(),
            show_quantities: true,
            quantities_tab_selected: true,
            active_profile: String::new(),
            workspace: crate::domain::workspace::WorkspaceState::default(),
            self_update_error: None,
        };
        save_prefs_to(&path, &prefs).expect("save");
        assert_eq!(load_prefs_from(&path), prefs);
        let raw = std::fs::read_to_string(&path).expect("read");
        assert!(raw.contains("dark"), "theme must be persisted: {raw}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn self_update_error_persists_through_prefs() {
        let path = temp_prefs_path("self_update_error");
        let mut prefs = AppPrefs::default();
        prefs.self_update_error = Some("update download failed: checksum mismatch".to_string());
        save_prefs_to(&path, &prefs).expect("save");
        assert_eq!(
            load_prefs_from(&path).self_update_error,
            Some("update download failed: checksum mismatch".to_string()),
            "a failed self-update note must survive a restart via prefs"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn workspace_visibility_prefs_persist_through_roundtrip() {
        let path = temp_prefs_path("workspace_visibility");
        let mut prefs = AppPrefs::default();
        prefs.show_pages = false;
        prefs.focus_mode = true;
        prefs.show_minimap = true;
        save_prefs_to(&path, &prefs).expect("save");
        let back = load_prefs_from(&path);
        assert!(!back.show_pages, "show_pages must survive round trip");
        assert!(back.focus_mode, "focus_mode must survive round trip");
        assert!(back.show_minimap, "show_minimap must survive round trip");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn default_styles_persist_through_prefs() {
        let path = temp_prefs_path("default_styles");
        let mut prefs = AppPrefs::default();
        let custom = MarkupStyle::default().with_stroke(palette::BLUE);
        prefs
            .default_styles
            .set_default(MarkupKind::Rectangle, custom);
        save_prefs_to(&path, &prefs).expect("save");
        let back = load_prefs_from(&path);
        assert_eq!(
            back.default_styles.get_default(MarkupKind::Rectangle),
            Some(&custom),
            "per-kind default survives a prefs round trip"
        );
        assert_eq!(
            back.default_styles.get_default(MarkupKind::Ellipse),
            None,
            "kinds without an override stay empty"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// Issue #459: preferences are written atomically — no temporary file is
    /// left behind and an existing file is replaced cleanly.
    #[test]
    fn save_prefs_is_atomic_and_leaves_no_temp_file() {
        let dir = std::env::temp_dir().join(format!(
            "rubric_prefs_atomic_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("prefs.json");
        let mut prefs = AppPrefs::default();
        prefs.theme = Theme::Dark;
        save_prefs_to(&path, &prefs).expect("save");
        assert_eq!(load_prefs_from(&path).theme, Theme::Dark);
        let leftovers: Vec<String> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );
        // Overwriting an existing prefs file still succeeds (rename replaces).
        prefs.theme = Theme::Light;
        save_prefs_to(&path, &prefs).expect("overwrite");
        assert_eq!(load_prefs_from(&path).theme, Theme::Light);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Issue #459: a failed rename must remove the temp file it created, not
    /// leak a `.prefs.json.<uuid>.tmp` sibling beside the user's config.
    #[test]
    fn save_prefs_removes_the_temp_file_when_the_rename_fails() {
        let dir = std::env::temp_dir().join(format!(
            "rubric_prefs_rename_fail_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create test dir");
        let target = dir.join("prefs.json");
        fs::create_dir_all(target.join("inner")).expect("occupy target with a directory");
        assert!(
            save_prefs_to(&target, &AppPrefs::default()).is_err(),
            "rename over a directory must fail"
        );
        let leftovers: Vec<String> = fs::read_dir(&dir)
            .expect("read dir")
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// Issue #485: out-of-range or non-finite persisted values never reach
    /// egui unchecked — every bad `ui_scale` loads clamped into 50–200 %.
    #[test]
    fn out_of_range_ui_scale_loads_clamped_and_never_panics() {
        for (raw, expected) in [
            ("0.0", 0.5_f32),
            ("-2.0", 0.5),
            ("1e9", 2.0),
            ("1e308", 1.0),
            ("null", 1.0),
        ] {
            let path = temp_prefs_path(&format!("bad_ui_scale_{raw}"));
            std::fs::write(&path, format!("{{\"ui_scale\": {raw}}}")).expect("write");
            let prefs = load_prefs_from(&path);
            assert!(
                prefs.ui_scale.is_finite() && (0.5..=2.0).contains(&prefs.ui_scale),
                "ui_scale {raw} loaded as {}",
                prefs.ui_scale
            );
            assert_eq!(prefs.ui_scale, expected, "ui_scale {raw}");
            let _ = std::fs::remove_file(&path);
        }
        // A wrong-typed value fails the whole parse and falls back to defaults.
        let path = temp_prefs_path("bad_ui_scale_string");
        std::fs::write(&path, "{\"ui_scale\": \"1.0\"}").expect("write");
        assert_eq!(load_prefs_from(&path).ui_scale, 1.0);
        let _ = std::fs::remove_file(&path);
    }

    /// Issue #485: loading a prefs file with a bad `ui_scale` rewrites it with
    /// the clamped value so the next launch does not see the bad value again.
    #[test]
    fn bad_ui_scale_is_rewritten_clamped_on_load() {
        let path = temp_prefs_path("rewrite_ui_scale");
        std::fs::write(&path, "{\"ui_scale\": 0.0, \"theme\": \"dark\"}").expect("write");
        let prefs = load_prefs_from(&path);
        assert_eq!(prefs.ui_scale, 0.5);
        assert_eq!(prefs.theme, Theme::Dark, "other prefs survive the repair");
        let raw = std::fs::read_to_string(&path).expect("read rewritten prefs");
        let on_disk: AppPrefs = serde_json::from_str(&raw).expect("rewritten prefs parse");
        assert_eq!(on_disk.ui_scale, 0.5, "bad value rewritten on disk: {raw}");
        let _ = std::fs::remove_file(&path);
    }

    /// Issue #485: an unwritable config dir must not stop the app starting —
    /// the clamped prefs are returned and the failed repair is ignored.
    #[test]
    fn bad_ui_scale_with_unwritable_dir_still_loads_clamped() {
        let dir = std::env::temp_dir().join(format!(
            "rubric_prefs_readonly_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        let path = dir.join("prefs.json");
        fs::write(&path, "{\"ui_scale\": 0.0}").expect("write");
        let mut perms = fs::metadata(&dir).expect("metadata").permissions();
        perms.set_readonly(true);
        fs::set_permissions(&dir, perms).expect("make dir read-only");
        let prefs = load_prefs_from(&path);
        // Restore write permission before asserting/cleaning up.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o755));
        }
        assert_eq!(prefs.ui_scale, 0.5);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Issue #485: zoom and the recent-tools cap are clamped too, and
    /// non-finite values fall back to defaults.
    #[test]
    fn sanitise_clamps_zoom_and_recents_and_replaces_non_finite() {
        let mut prefs = AppPrefs {
            ui_scale: f32::NAN,
            zoom: f32::INFINITY,
            tool_chest_max_recents: 0,
            ..AppPrefs::default()
        };
        assert!(prefs.sanitise());
        assert_eq!(prefs.ui_scale, 1.0);
        assert_eq!(prefs.zoom, 1.0);
        assert_eq!(prefs.tool_chest_max_recents, 1);
        assert!(
            !prefs.sanitise(),
            "already-sanitised prefs report no change"
        );
    }
}
