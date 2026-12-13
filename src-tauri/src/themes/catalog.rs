use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ThemeKind {
    Light,
    Dark,
}

/// A fully resolved Theme: every key present.
#[derive(Debug, Clone, Serialize, Type)]
pub struct Theme {
    /// The file stem; `builtin/light` and `builtin/dark` for the built-ins.
    pub id: String,
    pub name: String,
    pub kind: ThemeKind,
    pub colors: ThemeColors,
    pub fonts: ThemeFonts,
}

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

/// Font family names.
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
    pub kind: ThemeKind,
}

/// A Theme file as written: every key optional except `kind`.
#[derive(Deserialize)]
struct ThemeFile {
    name: Option<String>,
    kind: ThemeKind,
    #[serde(default)]
    colors: Map<String, Value>,
    #[serde(default)]
    fonts: Map<String, Value>,
}

/// The only reader of Theme files. Built-ins come first, one per kind.
pub struct Catalog {
    themes: Vec<Theme>,
}

impl Catalog {
    pub fn new() -> Self {
        let mut catalog = Self { themes: Vec::new() };
        for (id, json) in [
            ("builtin/light", include_str!("builtin/light.json")),
            ("builtin/dark", include_str!("builtin/dark.json")),
        ] {
            let theme = catalog.read(id, json).expect("built-in Theme is complete");
            catalog.themes.push(theme);
        }
        catalog
    }

    pub fn entries(&self) -> Vec<ThemeEntry> {
        self.themes
            .iter()
            .map(|theme| ThemeEntry {
                id: theme.id.clone(),
                name: theme.name.clone(),
                kind: theme.kind,
            })
            .collect()
    }

    /// The Theme `id` names, or the built-in of `kind` when it is unknown or of the other kind.
    pub fn resolve(&self, id: &str, kind: ThemeKind) -> Theme {
        self.themes
            .iter()
            .find(|theme| theme.id == id && theme.kind == kind)
            .unwrap_or_else(|| self.builtin(kind).expect("a built-in of every kind"))
            .clone()
    }

    fn builtin(&self, kind: ThemeKind) -> Option<&Theme> {
        self.themes.iter().find(|theme| theme.kind == kind)
    }

    /// Parses a Theme file, filling missing keys from the built-in of its kind; while the
    /// built-ins themselves are read there is none, so they must be complete.
    fn read(&self, id: &str, json: &str) -> serde_json::Result<Theme> {
        let file: ThemeFile = serde_json::from_str(json)?;
        let base = self.builtin(file.kind);
        Ok(Theme {
            id: id.to_owned(),
            name: file.name.unwrap_or_else(|| id.to_owned()),
            kind: file.kind,
            colors: fill(base.map(|b| &b.colors), file.colors)?,
            fonts: fill(base.map(|b| &b.fonts), file.fonts)?,
        })
    }
}

fn fill<T: Serialize + DeserializeOwned>(
    base: Option<&T>,
    keys: Map<String, Value>,
) -> serde_json::Result<T> {
    let mut merged = match base.map(serde_json::to_value).transpose()? {
        Some(Value::Object(base)) => base,
        _ => Map::new(),
    };
    merged.extend(keys);
    serde_json::from_value(Value::Object(merged))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_built_ins_carry_every_key() {
        // A built-in missing a key fails to read here, before any user Theme exists.
        let catalog = Catalog::new();

        let ids: Vec<_> = catalog.entries().into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["builtin/light", "builtin/dark"]);
    }

    #[test]
    fn a_theme_missing_keys_takes_them_from_the_built_in_of_its_kind() {
        let catalog = Catalog::new();
        let dark = catalog.resolve("builtin/dark", ThemeKind::Dark);

        let theme = catalog
            .read(
                "mine",
                r##"{ "kind": "dark", "colors": { "accent": "#ff0000" } }"##,
            )
            .unwrap();

        assert_eq!(theme.name, "mine");
        assert_eq!(theme.colors.accent, "#ff0000");
        assert_eq!(theme.colors.bg, dark.colors.bg);
        assert_eq!(theme.colors.p5, dark.colors.p5);
        assert_eq!(theme.fonts.code, dark.fonts.code);
    }

    #[test]
    fn an_unknown_or_wrong_kind_id_resolves_to_the_built_in_of_that_kind() {
        let catalog = Catalog::new();

        let unknown = catalog.resolve("gone", ThemeKind::Light);
        let wrong_kind = catalog.resolve("builtin/dark", ThemeKind::Light);

        assert_eq!(unknown.id, "builtin/light");
        assert_eq!(wrong_kind.id, "builtin/light");
        assert_eq!(wrong_kind.kind, ThemeKind::Light);
    }
}
