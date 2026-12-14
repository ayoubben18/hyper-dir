//! One user Theme file: parsed, every value validated, missing keys taken from the built-in of
//! its kind. Values reach a stylesheet, so only canonical colours and installed font names
//! get through; everything else is dropped with a problem line.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use super::catalog::{Theme, ThemeKind};
use super::fonts;

pub struct Read {
    pub theme: Theme,
    /// Keys dropped and fallbacks taken; the Theme is usable regardless. A nested key is named
    /// with its section (`colors.accnt: unknown key, ignored`).
    pub problems: Vec<String>,
}

/// `Err` is the one problem that makes the file unusable: it is not a JSON object or its
/// `kind` is missing or unknown. `builtin` gives the built-in Theme of a kind.
pub fn read(
    stem: &str,
    json: &str,
    builtin: impl FnOnce(ThemeKind) -> Theme,
) -> Result<Read, String> {
    let mut keys: Map<String, Value> =
        serde_json::from_str(json).map_err(|error| syntax_problem(stem, &error))?;
    let kind = keys
        .remove("kind")
        .and_then(|kind| serde_json::from_value::<ThemeKind>(kind).ok())
        .ok_or_else(|| format!("{stem}.json: \"kind\" must be \"light\" or \"dark\""))?;

    let mut problems = Vec::new();
    let mut theme = builtin(kind);
    theme.id = stem.to_owned();
    theme.name = stem.to_owned();
    for (key, value) in keys {
        match (key.as_str(), value) {
            ("name", Value::String(name)) if !name.trim().is_empty() => theme.name = name,
            ("colors", Value::Object(colors)) => edit(&mut theme.colors, |slots| {
                read_colors(slots, colors, &mut problems)
            }),
            ("fonts", Value::Object(families)) => edit(&mut theme.fonts, |slots| {
                read_fonts(slots, families, &mut problems)
            }),
            ("name" | "colors" | "fonts", _) => {
                problems.push(format!("{key}: wrong type, ignored"))
            }
            _ => problems.push(format!("{key}: unknown key, ignored")),
        }
    }
    Ok(Read { theme, problems })
}

fn read_colors(
    slots: &mut Map<String, Value>,
    colors: Map<String, Value>,
    problems: &mut Vec<String>,
) {
    for (key, value) in colors {
        let Some(slot) = slots.get_mut(&key) else {
            problems.push(format!("colors.{key}: unknown key, ignored"));
            continue;
        };
        match value.as_str().map(csscolorparser::parse) {
            Some(Ok(color)) => *slot = Value::String(color.to_css_hex().to_string()),
            _ => problems.push(format!("colors.{key}: not a colour, ignored")),
        }
    }
}

fn read_fonts(
    slots: &mut Map<String, Value>,
    families: Map<String, Value>,
    problems: &mut Vec<String>,
) {
    for (key, value) in families {
        let Some(Value::String(fallback)) = slots.get(&key).cloned() else {
            problems.push(format!("fonts.{key}: unknown key, ignored"));
            continue;
        };
        let Some(family) = value
            .as_str()
            .filter(|family| !family.trim().is_empty() && !family.chars().any(char::is_control))
        else {
            problems.push(format!("fonts.{key}: not a font name, ignored"));
            continue;
        };
        // The built-in fonts ship with the app rather than the Mac, so fontdb never sees them.
        if family.eq_ignore_ascii_case(&fallback) {
            continue;
        }
        if let Some(keyword) = fonts::system(family) {
            slots.insert(key, Value::String(keyword.to_owned()));
            continue;
        }
        match fonts::installed(family) {
            Some(installed) => {
                slots.insert(key, Value::String(installed));
            }
            None => problems.push(format!("{family} not installed, using {fallback}")),
        }
    }
}

/// Edits a struct of string slots through its JSON keys, so a file's key names it directly.
fn edit<T: Serialize + DeserializeOwned>(
    value: &mut T,
    change: impl FnOnce(&mut Map<String, Value>),
) {
    let Ok(Value::Object(mut slots)) = serde_json::to_value(&*value) else {
        unreachable!("Theme values serialize to an object");
    };
    change(&mut slots);
    *value = serde_json::from_value(Value::Object(slots)).expect("every slot is still a string");
}

/// `"ember.json: line 4, expected `,` or `}`"`.
fn syntax_problem(stem: &str, error: &serde_json::Error) -> String {
    let message = error.to_string();
    let location = format!(" at line {} column {}", error.line(), error.column());
    let message = message.strip_suffix(&location).unwrap_or(&message);
    format!("{stem}.json: line {}, {message}", error.line())
}
