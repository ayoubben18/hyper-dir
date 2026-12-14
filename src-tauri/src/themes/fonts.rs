use std::{collections::HashMap, sync::LazyLock};

/// Every installed font family, lowercased to its own spelling. Scanning the system fonts
/// takes a moment, so it happens the first time a user Theme names a font.
static FAMILIES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut database = fontdb::Database::new();
    database.load_system_fonts();
    database
        .faces()
        .flat_map(|face| &face.families)
        .map(|(family, _)| (family.to_lowercase(), family.clone()))
        .collect()
});

/// The CSS keywords for the Mac's own fonts (SF Pro, SF Mono, New York, SF Pro Rounded).
/// fontdb cannot see these, and a stylesheet names them bare, never quoted.
pub const SYSTEM: [&str; 5] = [
    "system-ui",
    "ui-sans-serif",
    "ui-serif",
    "ui-monospace",
    "ui-rounded",
];

/// The system font keyword, lowercased, or `None` when `family` is not one.
pub fn system(family: &str) -> Option<&'static str> {
    SYSTEM
        .into_iter()
        .find(|keyword| keyword.eq_ignore_ascii_case(family.trim()))
}

/// The family as installed on the Mac, matched without case, or `None` when it is not.
pub fn installed(family: &str) -> Option<String> {
    FAMILIES.get(&family.to_lowercase()).cloned()
}
