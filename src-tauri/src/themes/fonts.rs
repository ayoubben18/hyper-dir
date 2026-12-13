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

/// The family as installed on the Mac, matched without case, or `None` when it is not.
pub fn installed(family: &str) -> Option<String> {
    FAMILIES.get(&family.to_lowercase()).cloned()
}
