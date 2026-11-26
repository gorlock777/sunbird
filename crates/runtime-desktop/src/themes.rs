//! Custom CSS-variable theme loader and Midnight theme preset for Desktop
//! Phoenix.
//!
//! Parses `:root` / `body` CSS custom properties (`--bg-1`..`--bg-4`,
//! `--text-1`..`--text-5`, `--accent-1`..`--accent-5`, `--border`, `--hover`,
//! `--active`, etc.) from `.theme.css` files in `sunbird/themes/`, and
//! provides the built-in **Midnight** (`midnight.theme.css` by refact0r)
//! preset.

use std::{
   collections::HashMap,
   fs,
   path::{
      Path,
      PathBuf,
   },
   sync::{
      LazyLock,
      Mutex,
      PoisonError,
   },
};

/// HSLA color `[h, s, l, a]` with each component in `0.0..=1.0`, matching
/// GPUI's `Hsla` layout.
pub type Hsla = [f32; 4];

/// Resolved theme color palette.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemePalette {
   pub name:        String,
   pub author:      String,
   pub version:     String,
   pub description: String,
   pub bg_1:        Hsla,
   pub bg_2:        Hsla,
   pub bg_3:        Hsla,
   pub bg_4:        Hsla,
   pub text_1:      Hsla,
   pub text_2:      Hsla,
   pub text_3:      Hsla,
   pub text_4:      Hsla,
   pub text_5:      Hsla,
   pub accent:      Hsla,
   pub border:      Hsla,
   pub hover:       Hsla,
   pub active:      Hsla,
}

/// Built-in `midnight.theme.css` (refact0r, v2.1.1).
pub const MIDNIGHT_CSS: &str = r#"/**
 * @name midnight
 * @description a dark, customizable discord theme.
 * @author refact0r
 * @version 2.1.1
 */
:root {
    --text-1: hsl(220, 45%, 95%);
    --text-2: hsl(220, 25%, 70%);
    --text-3: hsl(220, 20%, 60%);
    --text-4: hsl(220, 15%, 40%);
    --text-5: hsl(220, 15%, 25%);
    --bg-1: hsla(220, 15%, 20%, 1);
    --bg-2: hsla(220, 15%, 16%, 1);
    --bg-3: hsla(220, 15%, 13%, 1);
    --bg-4: hsla(220, 15%, 10%, 1);
    --hover: hsla(221, 19%, 40%, 0.1);
    --active: hsla(220, 19%, 40%, 0.2);
    --accent-2: oklch(70% 0.1 215);
    --border: var(--active);
}
"#;

impl Default for ThemePalette {
   fn default() -> Self {
      parse_theme_css(MIDNIGHT_CSS, "midnight")
   }
}

struct ThemeState {
   themes_dir: Option<PathBuf>,
   active:     Option<String>,
   palette:    Option<ThemePalette>,
}

static STATE: LazyLock<Mutex<ThemeState>> = LazyLock::new(|| {
   Mutex::new(ThemeState {
      themes_dir: None,
      active:     None,
      palette:    None,
   })
});

/// Initializes the themes directory (`<sunbird>/themes`) and restores any
/// previously selected theme.
pub fn init(sunbird_dir: &Path) {
   let dir = sunbird_dir.join("themes");
   let _ = fs::create_dir_all(&dir);
   let midnight_path = dir.join("midnight.theme.css");
   if !midnight_path.exists() {
      let _ = fs::write(&midnight_path, MIDNIGHT_CSS);
   }

   let active_file = sunbird_dir.join("active-theme.txt");
   let active = fs::read_to_string(&active_file)
      .ok()
      .map(|s| s.trim().to_owned())
      .filter(|s| !s.is_empty());

   let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
   state.themes_dir = Some(dir.clone());
   if let Some(name) = active {
      let path = dir.join(&name);
      if let Ok(css) = fs::read_to_string(&path) {
         state.palette = Some(parse_theme_css(&css, &name));
         state.active = Some(name);
      }
   }
}

/// Returns the themes directory path, if initialized.
pub fn themes_dir() -> Option<PathBuf> {
   STATE
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .themes_dir
      .clone()
}

/// Lists available `.theme.css` / `.css` files in `sunbird/themes/`.
pub fn list_themes() -> Vec<ThemePalette> {
   let Some(dir) = themes_dir() else {
      return vec![ThemePalette::default()];
   };
   let mut out = Vec::new();
   if let Ok(entries) = fs::read_dir(&dir) {
      for entry in entries.flatten() {
         let path = entry.path();
         let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
         };
         if !name.ends_with(".css") {
            continue;
         }
         if let Ok(css) = fs::read_to_string(&path) {
            out.push(parse_theme_css(&css, name));
         }
      }
   }
   out.sort_by(|a, b| a.name.cmp(&b.name));
   if out.is_empty() {
      out.push(ThemePalette::default());
   }
   out
}

/// Returns the currently active theme name, if any.
pub fn active_name() -> Option<String> {
   STATE
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .active
      .clone()
}

/// Returns the currently active [`ThemePalette`], if any.
pub fn active_palette() -> Option<ThemePalette> {
   STATE
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .palette
      .clone()
}

/// Applies a theme by filename (e.g. `"midnight.theme.css"`), or clears it
/// when `None`.
pub fn set_active(file_name: Option<&str>) {
   let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
   let Some(dir) = state.themes_dir.clone() else {
      return;
   };
   let active_file = dir.parent().unwrap_or(&dir).join("active-theme.txt");
   match file_name {
      Some(name) => {
         let path = dir.join(name);
         let css = fs::read_to_string(&path).unwrap_or_else(|_| MIDNIGHT_CSS.to_owned());
         state.palette = Some(parse_theme_css(&css, name));
         state.active = Some(name.to_owned());
         let _ = fs::write(&active_file, name);
      },
      None => {
         state.palette = None;
         state.active = None;
         let _ = fs::remove_file(&active_file);
      },
   }
}

/// Parses `@name`, `@author`, `@version`, `@description` metadata and `:root`
/// CSS variables into a [`ThemePalette`].
pub fn parse_theme_css(css: &str, fallback_name: &str) -> ThemePalette {
   let mut name = fallback_name.to_owned();
   let mut author = String::new();
   let mut version = String::new();
   let mut description = String::new();
   let mut vars: HashMap<String, String> = HashMap::new();

   for line in css.lines() {
      let trimmed = line.trim().trim_start_matches('*').trim();
      if let Some(rest) = trimmed.strip_prefix("@name ") {
         name = rest.trim().to_owned();
      } else if let Some(rest) = trimmed.strip_prefix("@author ") {
         author = rest.trim().to_owned();
      } else if let Some(rest) = trimmed.strip_prefix("@version ") {
         version = rest.trim().to_owned();
      } else if let Some(rest) = trimmed.strip_prefix("@description ") {
         description = rest.trim().to_owned();
      } else if let Some(rest) = trimmed.strip_prefix("--")
         && let Some((k, v)) = rest.split_once(':')
      {
         let val = v.split(';').next().unwrap_or("").trim().to_owned();
         vars.insert(format!("--{}", k.trim()), val);
      }
   }

   let resolve = |key: &str, default: Hsla| -> Hsla {
      resolve_var(&vars, key, 0).unwrap_or(default)
   };

   ThemePalette {
      name,
      author,
      version,
      description,
      bg_1: resolve("--bg-1", [0.61, 0.15, 0.20, 1.0]),
      bg_2: resolve("--bg-2", [0.61, 0.15, 0.16, 1.0]),
      bg_3: resolve("--bg-3", [0.61, 0.15, 0.13, 1.0]),
      bg_4: resolve("--bg-4", [0.61, 0.15, 0.10, 1.0]),
      text_1: resolve("--text-1", [0.61, 0.45, 0.95, 1.0]),
      text_2: resolve("--text-2", [0.61, 0.25, 0.70, 1.0]),
      text_3: resolve("--text-3", [0.61, 0.20, 0.60, 1.0]),
      text_4: resolve("--text-4", [0.61, 0.15, 0.40, 1.0]),
      text_5: resolve("--text-5", [0.61, 0.15, 0.25, 1.0]),
      accent: resolve("--accent-2", [0.56, 0.60, 0.62, 1.0]),
      border: resolve("--border", [0.61, 0.19, 0.40, 0.20]),
      hover: resolve("--hover", [0.61, 0.19, 0.40, 0.10]),
      active: resolve("--active", [0.61, 0.19, 0.40, 0.20]),
   }
}

fn resolve_var(vars: &HashMap<String, String>, key: &str, depth: u8) -> Option<Hsla> {
   if depth > 6 {
      return None;
   }
   let raw = vars.get(key)?.trim();
   if let Some(inner) = raw.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
      return resolve_var(vars, inner.trim(), depth + 1);
   }
   parse_color(raw)
}

fn parse_color(raw: &str) -> Option<Hsla> {
   let s = raw.trim();
   if let Some(inner) = s
      .strip_prefix("hsla(")
      .or_else(|| s.strip_prefix("hsl("))
      .and_then(|v| v.strip_suffix(')'))
   {
      let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
      if parts.len() >= 3 {
         let h = parts[0].parse::<f32>().ok()? / 360.0;
         let sat = parts[1].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
         let l = parts[2].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
         let a = parts
            .get(3)
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(1.0);
         return Some([h.rem_euclid(1.0), sat.clamp(0.0, 1.0), l.clamp(0.0, 1.0), a.clamp(0.0, 1.0)]);
      }
   }
   if let Some(inner) = s.strip_prefix("oklch(").and_then(|v| v.strip_suffix(')')) {
      let parts: Vec<&str> = inner.split_whitespace().collect();
      if parts.len() >= 3 {
         let l = parts[0].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
         let c = parts[1].parse::<f32>().ok()?;
         let h = parts[2].parse::<f32>().ok()? / 360.0;
         return Some([h.rem_euclid(1.0), (c * 4.0).clamp(0.0, 1.0), l.clamp(0.0, 1.0), 1.0]);
      }
   }
   None
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn parses_midnight_theme_metadata_and_colors() {
      let palette = parse_theme_css(MIDNIGHT_CSS, "midnight.theme.css");
      assert_eq!(palette.name, "midnight");
      assert_eq!(palette.author, "refact0r");
      assert_eq!(palette.version, "2.1.1");
      assert!((palette.bg_4[2] - 0.10).abs() < 0.01);
      assert!((palette.text_1[2] - 0.95).abs() < 0.01);
   }
}
