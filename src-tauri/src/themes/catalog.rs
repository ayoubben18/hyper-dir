use serde::{Deserialize, Serialize};
use serde_json::json;
use specta::Type;
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
};

use super::file;

pub const BUILTIN_LIGHT: &str = "builtin/light";
pub const BUILTIN_DARK: &str = "builtin/dark";

/// The other built-in Themes, listed after Light and Dark in this order. Their ids are
/// `builtin/<stem>`; the `/` keeps them apart from every user file stem.
const OTHER_BUILTINS: [(&str, &str); 11] = [
    (
        "builtin/catppuccin-latte",
        include_str!("builtin/catppuccin-latte.json"),
    ),
    (
        "builtin/gruvbox-light",
        include_str!("builtin/gruvbox-light.json"),
    ),
    (
        "builtin/rose-pine-dawn",
        include_str!("builtin/rose-pine-dawn.json"),
    ),
    (
        "builtin/solarized-light",
        include_str!("builtin/solarized-light.json"),
    ),
    (
        "builtin/catppuccin-mocha",
        include_str!("builtin/catppuccin-mocha.json"),
    ),
    ("builtin/dracula", include_str!("builtin/dracula.json")),
    (
        "builtin/gruvbox-dark",
        include_str!("builtin/gruvbox-dark.json"),
    ),
    ("builtin/nord", include_str!("builtin/nord.json")),
    ("builtin/rose-pine", include_str!("builtin/rose-pine.json")),
    ("builtin/slate", include_str!("builtin/slate.json")),
    (
        "builtin/tokyo-night",
        include_str!("builtin/tokyo-night.json"),
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ThemeKind {
    Light,
    Dark,
}

/// A fully resolved Theme: every key present.
#[derive(Debug, Clone, Serialize, Type)]
pub struct Theme {
    /// The file stem; `builtin/<name>` for the built-ins.
    pub id: String,
    pub name: String,
    pub kind: ThemeKind,
    pub colors: ThemeColors,
    pub fonts: ThemeFonts,
}

/// Every colour is a canonical hex value the catalog produced, never a file's raw text.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ThemeColors {
    pub bg: String,
    pub surface: String,
    pub surface2: String,
    pub surface3: String,
    pub border: String,
    pub border_strong: String,
    pub text: String,
    pub text2: String,
    pub text3: String,
    pub accent: String,
    pub accent_soft: String,
    pub on_accent: String,
    #[serde(rename = "match")]
    pub match_: String,
    pub ok: String,
    pub warn: String,
    pub danger: String,
    /// Project identity colours.
    pub p1: String,
    pub p2: String,
    pub p3: String,
    pub p4: String,
    pub p5: String,
}

/// Font family names: the built-in's, or one installed on the Mac.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ThemeFonts {
    pub ui: String,
    pub code: String,
}

/// What the Settings pickers list.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ThemeEntry {
    pub id: String,
    pub name: String,
    /// `null` for an invalid file, whose kind is unknown: both pickers list it.
    pub kind: Option<ThemeKind>,
    pub status: ThemeStatus,
    /// One line per problem with the file, ready to show.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ThemeStatus {
    /// Selectable; a broken save still shows its last good version, with the error in `problems`.
    Ok,
    /// Broken since launch: listed, not selectable.
    Invalid,
    /// The chosen Theme of this kind has no file; the built-in is shown meanwhile.
    Missing,
}

#[derive(Deserialize)]
struct BuiltinFile {
    name: String,
    kind: ThemeKind,
    colors: ThemeColors,
    fonts: ThemeFonts,
}

struct UserFile {
    last_good: Option<Theme>,
    problems: Vec<String>,
}

/// The only reader of Theme files: the compiled-in built-ins and every `*.json` in the
/// themes folder, keyed by file stem.
pub struct Catalog {
    folder: PathBuf,
    /// The fallback of each kind: what a missing key or an unusable id resolves to.
    light: Theme,
    dark: Theme,
    others: Vec<Theme>,
    files: BTreeMap<String, UserFile>,
    /// The last name read for every id since launch, so a deleted Theme keeps its label.
    names: HashMap<String, String>,
}

impl Catalog {
    /// Creates `folder` if needed and reads every Theme file in it. Never fails: a folder
    /// that cannot be read lists only the built-ins.
    pub fn open(folder: PathBuf) -> Self {
        let _ = fs::create_dir_all(&folder);
        let mut catalog = Self {
            folder,
            light: builtin(BUILTIN_LIGHT, include_str!("builtin/light.json")),
            dark: builtin(BUILTIN_DARK, include_str!("builtin/dark.json")),
            others: OTHER_BUILTINS
                .iter()
                .map(|(id, json)| builtin(id, json))
                .collect(),
            files: BTreeMap::new(),
            names: HashMap::new(),
        };
        catalog.reload();
        catalog
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Reads the folder again. A file that no longer reads keeps its last good version.
    pub fn reload(&mut self) {
        let mut previous = std::mem::take(&mut self.files);
        for (stem, path) in theme_files(&self.folder) {
            let read = fs::read_to_string(&path)
                .map_err(|error| format!("{stem}.json: {error}"))
                .and_then(|json| file::read(&stem, &json, |kind| self.fallback(kind).clone()));
            let user_file = match read {
                Ok(read) => {
                    self.names.insert(stem.clone(), read.theme.name.clone());
                    UserFile {
                        last_good: Some(read.theme),
                        problems: read.problems,
                    }
                }
                Err(problem) => UserFile {
                    last_good: previous.remove(&stem).and_then(|file| file.last_good),
                    problems: vec![problem],
                },
            };
            self.files.insert(stem, user_file);
        }
    }

    /// Built-ins first, then user Themes by name. A chosen id with no Theme of its kind is
    /// listed as missing.
    pub fn entries(&self, light: &str, dark: &str) -> Vec<ThemeEntry> {
        let mut users: Vec<_> = self
            .files
            .iter()
            .map(|(stem, file)| match &file.last_good {
                Some(theme) => entry(theme, ThemeStatus::Ok, file.problems.clone()),
                None => ThemeEntry {
                    id: stem.clone(),
                    name: stem.clone(),
                    kind: None,
                    status: ThemeStatus::Invalid,
                    problems: file.problems.clone(),
                },
            })
            .collect();
        users.sort_by_key(|entry| entry.name.to_lowercase());

        let mut entries = vec![
            entry(&self.light, ThemeStatus::Ok, Vec::new()),
            entry(&self.dark, ThemeStatus::Ok, Vec::new()),
        ];
        entries.extend(
            self.others
                .iter()
                .map(|theme| entry(theme, ThemeStatus::Ok, Vec::new())),
        );
        entries.extend(users);
        for (id, kind) in [(light, ThemeKind::Light), (dark, ThemeKind::Dark)] {
            let listed = entries
                .iter()
                .any(|e| e.id == id && e.kind.is_none_or(|k| k == kind));
            if !listed {
                entries.push(ThemeEntry {
                    id: id.to_owned(),
                    name: self.names.get(id).cloned().unwrap_or_else(|| id.to_owned()),
                    kind: Some(kind),
                    status: ThemeStatus::Missing,
                    problems: Vec::new(),
                });
            }
        }
        entries
    }

    /// The Theme `id` names, or the fallback built-in of `kind` when it has no usable Theme of that kind.
    pub fn resolve(&self, id: &str, kind: ThemeKind) -> Theme {
        let fallback = self.fallback(kind);
        if id == fallback.id {
            return fallback.clone();
        }
        self.others
            .iter()
            .find(|theme| theme.id == id)
            .or_else(|| self.files.get(id).and_then(|file| file.last_good.as_ref()))
            .filter(|theme| theme.kind == kind)
            .unwrap_or(fallback)
            .clone()
    }

    /// Writes every key of `theme` to a new file in the folder, named after it with the first
    /// free `-2`, `-3`… suffix, and returns its path. Existing files are never overwritten.
    pub fn create_from(&self, theme: &Theme) -> io::Result<PathBuf> {
        let slug = slug(&theme.name);
        let mut n = 2;
        loop {
            let path = self.folder.join(format!("{slug}-{n}.json"));
            match fs::File::create_new(&path) {
                Ok(created) => {
                    let contents = json!({
                        "name": format!("{} {n}", theme.name),
                        "kind": theme.kind,
                        "colors": theme.colors,
                        "fonts": theme.fonts,
                    });
                    serde_json::to_writer_pretty(created, &contents)?;
                    return Ok(path);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => n += 1,
                Err(error) => return Err(error),
            }
        }
    }

    fn fallback(&self, kind: ThemeKind) -> &Theme {
        match kind {
            ThemeKind::Light => &self.light,
            ThemeKind::Dark => &self.dark,
        }
    }
}

fn builtin(id: &str, json: &str) -> Theme {
    let file: BuiltinFile = serde_json::from_str(json).expect("built-in Theme is complete");
    Theme {
        id: id.to_owned(),
        name: file.name,
        kind: file.kind,
        colors: file.colors,
        fonts: file.fonts,
    }
}

fn entry(theme: &Theme, status: ThemeStatus, problems: Vec<String>) -> ThemeEntry {
    ThemeEntry {
        id: theme.id.clone(),
        name: theme.name.clone(),
        kind: Some(theme.kind),
        status,
        problems,
    }
}

/// `(stem, path)` of every `*.json` file in `folder`; dotfiles (editor and Finder leftovers)
/// are skipped.
fn theme_files(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(dir) = fs::read_dir(folder) else {
        return Vec::new();
    };
    dir.flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| {
            let stem = path.file_stem()?.to_str()?.to_owned();
            (!stem.starts_with('.')).then_some((stem, path))
        })
        .collect()
}

/// A file stem made of lowercase letters, digits and `-`: never a path separator or `..`.
fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        "theme".into()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A catalog over a fresh themes folder of its own holding `files`.
    fn catalog_with(name: &str, files: &[(&str, &str)]) -> Catalog {
        let folder =
            std::env::temp_dir().join(format!("hyper-dir-themes-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        for (file_name, json) in files {
            fs::write(folder.join(file_name), json).unwrap();
        }
        Catalog::open(folder)
    }

    fn entry_for<'a>(entries: &'a [ThemeEntry], id: &str) -> &'a ThemeEntry {
        entries.iter().find(|e| e.id == id).expect("listed")
    }

    #[test]
    fn both_built_ins_carry_every_key() {
        // A built-in missing a key fails to read here, before any user Theme exists.
        let catalog = catalog_with("built-ins", &[]);

        let ids: Vec<_> = catalog
            .entries(BUILTIN_LIGHT, BUILTIN_DARK)
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(ids[..2], [BUILTIN_LIGHT, BUILTIN_DARK]);
        assert_eq!(ids.len(), 2 + OTHER_BUILTINS.len());
    }

    #[test]
    fn every_built_in_resolves_under_its_own_kind_only() {
        let catalog = catalog_with("other-built-ins", &[]);

        for theme in &catalog.others {
            let other = match theme.kind {
                ThemeKind::Light => ThemeKind::Dark,
                ThemeKind::Dark => ThemeKind::Light,
            };
            assert_eq!(catalog.resolve(&theme.id, theme.kind).id, theme.id);
            assert_ne!(catalog.resolve(&theme.id, other).id, theme.id);
        }
    }

    #[test]
    fn every_built_in_keeps_its_text_readable() {
        // WCAG AA: 4.5:1 for text, 3:1 for coloured marks against the panel they sit on.
        let catalog = catalog_with("readable", &[]);
        let all = [&catalog.light, &catalog.dark]
            .into_iter()
            .chain(&catalog.others);

        for theme in all {
            let c = &theme.colors;
            let pairs = [
                ("text/bg", &c.text, &c.bg, 4.5),
                ("text/surface2", &c.text, &c.surface2, 4.5),
                ("text2/bg", &c.text2, &c.bg, 4.5),
                ("text2/surface2", &c.text2, &c.surface2, 4.5),
                ("text3/bg", &c.text3, &c.bg, 4.5),
                ("text3/surface", &c.text3, &c.surface, 4.5),
                ("text/match", &c.text, &c.match_, 4.5),
                ("onAccent/accent", &c.on_accent, &c.accent, 4.5),
                ("accent", &c.accent, &c.surface, 3.0),
                ("ok", &c.ok, &c.surface, 3.0),
                ("warn", &c.warn, &c.surface, 3.0),
                ("danger", &c.danger, &c.surface, 3.0),
            ];
            for (what, a, b, least) in pairs {
                let ratio = contrast(a, b);
                assert!(ratio >= least, "{} {what}: {ratio:.2}", theme.id);
            }
        }
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let luminance = |hex: &str| {
            let channel = |i: usize| {
                let v = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
                if v <= 0.039_28 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
        };
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn a_theme_missing_keys_takes_them_from_the_built_in_of_its_kind() {
        let catalog = catalog_with(
            "missing-keys",
            &[(
                "mine.json",
                r##"{ "kind": "dark", "colors": { "accent": "#ff0000" } }"##,
            )],
        );
        let dark = catalog.resolve(BUILTIN_DARK, ThemeKind::Dark);

        let theme = catalog.resolve("mine", ThemeKind::Dark);

        assert_eq!(theme.name, "mine");
        assert_eq!(theme.colors.accent, "#ff0000");
        assert_eq!(theme.colors.bg, dark.colors.bg);
        assert_eq!(theme.colors.p5, dark.colors.p5);
        assert_eq!(theme.fonts.code, dark.fonts.code);
    }

    #[test]
    fn an_unknown_or_wrong_kind_id_resolves_to_the_built_in_of_that_kind() {
        let catalog = catalog_with("unknown-id", &[]);

        let unknown = catalog.resolve("gone", ThemeKind::Light);
        let wrong_kind = catalog.resolve(BUILTIN_DARK, ThemeKind::Light);

        assert_eq!(unknown.id, BUILTIN_LIGHT);
        assert_eq!(wrong_kind.id, BUILTIN_LIGHT);
        assert_eq!(wrong_kind.kind, ThemeKind::Light);
    }

    #[test]
    fn default_settings_choose_the_built_ins() {
        let catalog = catalog_with("defaults", &[]);
        let settings = crate::settings::Settings::default();

        let entries = catalog.entries(&settings.light_theme, &settings.dark_theme);

        assert!(entries.iter().all(|e| e.status == ThemeStatus::Ok));
        let light = catalog.resolve(&settings.light_theme, ThemeKind::Light);
        let dark = catalog.resolve(&settings.dark_theme, ThemeKind::Dark);
        assert_eq!(
            (light.id.as_str(), dark.id.as_str()),
            (BUILTIN_LIGHT, BUILTIN_DARK)
        );
    }

    #[test]
    fn colours_reach_the_theme_only_in_canonical_form() {
        let catalog = catalog_with(
            "colours",
            &[(
                "mine.json",
                r##"{ "kind": "dark", "colors": {
                    "accent": "rgb(255, 0, 0)",
                    "bg": "red; } body { display:none",
                    "text": 12
                } }"##,
            )],
        );
        let dark = catalog.resolve(BUILTIN_DARK, ThemeKind::Dark);

        let theme = catalog.resolve("mine", ThemeKind::Dark);

        assert_eq!(theme.colors.accent, "#ff0000");
        assert_eq!(theme.colors.bg, dark.colors.bg);
        assert_eq!(theme.colors.text, dark.colors.text);
        let entries = catalog.entries(BUILTIN_LIGHT, "mine");
        let mut problems = entry_for(&entries, "mine").problems.clone();
        problems.sort();
        assert_eq!(
            problems,
            [
                "colors.bg: not a colour, ignored",
                "colors.text: not a colour, ignored"
            ]
        );
    }

    #[test]
    fn a_font_must_be_installed_or_the_built_in() {
        let catalog = catalog_with(
            "fonts",
            &[
                (
                    "absent.json",
                    r#"{ "kind": "dark", "fonts": { "ui": "Geist Sans", "code": "No Such Font Hyperdir" } }"#,
                ),
                (
                    "control.json",
                    r#"{ "kind": "dark", "fonts": { "ui": "Helvetica\u0007" } }"#,
                ),
                (
                    "installed.json",
                    r#"{ "kind": "dark", "fonts": { "ui": "helvetica" } }"#,
                ),
                (
                    "system.json",
                    r#"{ "kind": "dark", "fonts": { "ui": "System-UI", "code": "ui-monospace" } }"#,
                ),
            ],
        );
        let dark = catalog.resolve(BUILTIN_DARK, ThemeKind::Dark);
        let entries = catalog.entries(BUILTIN_LIGHT, BUILTIN_DARK);

        let absent = catalog.resolve("absent", ThemeKind::Dark);
        assert_eq!(absent.fonts.ui, dark.fonts.ui);
        assert_eq!(absent.fonts.code, dark.fonts.code);
        assert_eq!(
            entry_for(&entries, "absent").problems,
            [format!(
                "No Such Font Hyperdir not installed, using {}",
                dark.fonts.code
            )]
        );

        let control = catalog.resolve("control", ThemeKind::Dark);
        assert_eq!(control.fonts.ui, dark.fonts.ui);
        assert_eq!(
            entry_for(&entries, "control").problems,
            ["fonts.ui: not a font name, ignored"]
        );

        // The Mac's own fonts pass as their CSS keyword, lowercased.
        let system = catalog.resolve("system", ThemeKind::Dark);
        assert_eq!(
            (system.fonts.ui.as_str(), system.fonts.code.as_str()),
            ("system-ui", "ui-monospace")
        );
        assert!(entry_for(&entries, "system").problems.is_empty());

        if cfg!(target_os = "macos") {
            // Stored in the installed family's own spelling.
            assert_eq!(
                catalog.resolve("installed", ThemeKind::Dark).fonts.ui,
                "Helvetica"
            );
            assert!(entry_for(&entries, "installed").problems.is_empty());
        }
    }

    #[test]
    fn unknown_keys_are_dropped_with_a_problem() {
        let catalog = catalog_with(
            "unknown-keys",
            &[(
                "mine.json",
                r##"{ "kind": "light", "accnt": "#ff0000", "colors": { "accnt": "#ff0000", "ok": "#00ff00" } }"##,
            )],
        );

        let theme = catalog.resolve("mine", ThemeKind::Light);

        assert_eq!(theme.colors.ok, "#00ff00");
        let entries = catalog.entries("mine", BUILTIN_DARK);
        let mine = entry_for(&entries, "mine");
        assert_eq!(mine.status, ThemeStatus::Ok);
        assert_eq!(
            mine.problems,
            [
                "accnt: unknown key, ignored",
                "colors.accnt: unknown key, ignored"
            ]
        );
    }

    #[test]
    fn a_file_broken_since_launch_is_listed_invalid_with_its_line() {
        let catalog = catalog_with(
            "broken-at-launch",
            &[
                (
                    "bad.json",
                    "{\n  \"kind\": \"dark\",\n  \"name\": \"Bad\"\n  \"colors\": {}\n}",
                ),
                ("kindless.json", r#"{ "name": "Kindless" }"#),
            ],
        );

        let entries = catalog.entries(BUILTIN_LIGHT, "bad");

        let bad = entry_for(&entries, "bad");
        assert_eq!((bad.kind, bad.status), (None, ThemeStatus::Invalid));
        assert_eq!(bad.problems.len(), 1);
        assert!(
            bad.problems[0].starts_with("bad.json: line 4, "),
            "{:?}",
            bad.problems
        );
        let kindless = entry_for(&entries, "kindless");
        assert_eq!(kindless.status, ThemeStatus::Invalid);
        assert_eq!(catalog.resolve("bad", ThemeKind::Dark).id, BUILTIN_DARK);
    }

    #[test]
    fn a_broken_save_keeps_the_last_good_version() {
        let good = r##"{ "kind": "dark", "colors": { "accent": "#ff0000" } }"##;
        let mut catalog = catalog_with("broken-save", &[("ember.json", good)]);
        let path = catalog.folder().join("ember.json");

        fs::write(&path, "{ \"kind\": \"dark\", ").unwrap();
        catalog.reload();

        assert_eq!(
            catalog.resolve("ember", ThemeKind::Dark).colors.accent,
            "#ff0000"
        );
        let entries = catalog.entries(BUILTIN_LIGHT, "ember");
        let ember = entry_for(&entries, "ember");
        assert_eq!(ember.status, ThemeStatus::Ok);
        assert!(
            ember.problems[0].starts_with("ember.json: line 1, "),
            "{:?}",
            ember.problems
        );

        fs::write(&path, good).unwrap();
        catalog.reload();
        let entries = catalog.entries(BUILTIN_LIGHT, "ember");
        assert!(entry_for(&entries, "ember").problems.is_empty());
    }

    #[test]
    fn a_deleted_chosen_theme_falls_back_and_returns_with_its_file() {
        let json = r##"{ "name": "Ember", "kind": "dark", "colors": { "accent": "#ff0000" } }"##;
        let mut catalog = catalog_with("deleted", &[("ember.json", json)]);
        let path = catalog.folder().join("ember.json");

        fs::remove_file(&path).unwrap();
        catalog.reload();

        assert_eq!(catalog.resolve("ember", ThemeKind::Dark).id, BUILTIN_DARK);
        let entries = catalog.entries(BUILTIN_LIGHT, "ember");
        let ember = entry_for(&entries, "ember");
        assert_eq!(
            (ember.name.as_str(), ember.kind, ember.status),
            ("Ember", Some(ThemeKind::Dark), ThemeStatus::Missing)
        );

        fs::write(&path, json).unwrap();
        catalog.reload();

        assert_eq!(
            catalog.resolve("ember", ThemeKind::Dark).colors.accent,
            "#ff0000"
        );
        let entries = catalog.entries(BUILTIN_LIGHT, "ember");
        assert!(entries.iter().all(|e| e.status == ThemeStatus::Ok));
    }

    #[test]
    fn new_theme_from_current_takes_a_free_stem_and_never_overwrites() {
        let taken = r#"{ "name": "Taken", "kind": "light" }"#;
        let mut catalog = catalog_with("create-from", &[("dark-2.json", taken)]);
        let dark = catalog.resolve(BUILTIN_DARK, ThemeKind::Dark);

        let first = catalog.create_from(&dark).unwrap();
        let second = catalog.create_from(&dark).unwrap();

        let folder = catalog.folder().to_owned();
        assert_eq!(first, folder.join("dark-3.json"));
        assert_eq!(second, folder.join("dark-4.json"));
        assert_eq!(
            fs::read_to_string(folder.join("dark-2.json")).unwrap(),
            taken
        );

        catalog.reload();
        let copy = catalog.resolve("dark-3", ThemeKind::Dark);
        assert_eq!(copy.name, "Dark 3");
        assert_eq!(
            serde_json::to_value((&copy.colors, &copy.fonts)).unwrap(),
            serde_json::to_value((&dark.colors, &dark.fonts)).unwrap()
        );
        let entries = catalog.entries(BUILTIN_LIGHT, "dark-3");
        assert!(entry_for(&entries, "dark-3").problems.is_empty());
    }
}
