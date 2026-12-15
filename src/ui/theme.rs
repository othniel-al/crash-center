//! Palet warna terang/gelap + stylesheet GTK (template dengan token `@nama@`).

use gtk::prelude::*;

pub struct Palette(pub &'static [(&'static str, &'static str)]);

pub const LIGHT: Palette = Palette(&[
    ("bg", "#ffffff"),
    ("sidebar", "#f7f7f8"),
    ("list", "#fbfbfc"),
    ("surface", "#ffffff"),
    ("border", "#e8e8ec"),
    ("border2", "#e0e1e6"),
    ("text", "#18181b"),
    ("text2", "#3f4553"),
    ("muted", "#5b6270"),
    ("accent", "#1666d3"),
    ("accenthover", "#1257b5"),
    ("accenttext", "#1249a8"),
    ("accentbg", "#e9eefb"),
    ("selbg", "#f0f6ff"),
    ("selborder", "#1666d3"),
    ("code", "#f1f2f4"),
    ("track", "#eceef2"),
    ("critbg", "#fef3f2"),
    ("critfg", "#b42318"),
    ("warnbg", "#fffaeb"),
    ("warnfg", "#93370d"),
    ("taskbg", "#eff4ff"),
    ("taskfg", "#1849a9"),
    ("okbg", "#ecfdf3"),
    ("okfg", "#067647"),
    ("manbg", "#eceef2"),
    ("manfg", "#3f4553"),
    ("dotcrit", "#d92d20"),
    ("dotwarn", "#f79009"),
    ("dotok", "#12b76a"),
    ("chipbg", "#18181b"),
    ("chipfg", "#ffffff"),
    ("hover", "#f3f4f7"),
    ("danger", "#b42318"),
]);

pub const DARK: Palette = Palette(&[
    ("bg", "#1d2027"),
    ("sidebar", "#121418"),
    ("list", "#181b21"),
    ("surface", "#22262e"),
    ("border", "#2a2e37"),
    ("border2", "#343945"),
    ("text", "#eceef2"),
    ("text2", "#c3c8d2"),
    ("muted", "#9aa1af"),
    ("accent", "#2f6fe0"),
    ("accenthover", "#3a7cf0"),
    ("accenttext", "#9cc2ff"),
    ("accentbg", "#1f2d47"),
    ("selbg", "#1b2a45"),
    ("selborder", "#5b9dff"),
    ("code", "#2a2e37"),
    ("track", "#2a2e37"),
    ("critbg", "#3a1b1a"),
    ("critfg", "#ff9a92"),
    ("warnbg", "#3a2a12"),
    ("warnfg", "#f5c26b"),
    ("taskbg", "#1c2a47"),
    ("taskfg", "#8db8ff"),
    ("okbg", "#14301f"),
    ("okfg", "#6ee7a0"),
    ("manbg", "#2a2e37"),
    ("manfg", "#c3c8d2"),
    ("dotcrit", "#f04438"),
    ("dotwarn", "#f79009"),
    ("dotok", "#32d583"),
    ("chipbg", "#eceef2"),
    ("chipfg", "#16181d"),
    ("hover", "#2a2e37"),
    ("danger", "#ff9a92"),
]);

const TEMPLATE: &str = include_str!("style.css");

pub fn css(p: &Palette) -> String {
    let mut out = TEMPLATE.to_string();
    for (k, v) in p.0 {
        out = out.replace(&format!("@{k}@"), v);
    }
    out
}

/// Pasang tema pada provider (dan beri tahu GTK agar widget bawaan ikut gelap/terang).
pub fn apply(provider: &gtk::CssProvider, dark: bool) {
    if let Err(e) = provider.load_from_data(css(if dark { &DARK } else { &LIGHT }).as_bytes()) {
        eprintln!("CSS tidak valid: {e}");
    }
    if let Some(s) = gtk::Settings::default() {
        s.set_gtk_application_prefer_dark_theme(dark);
    }
}

pub fn system_prefers_dark() -> bool {
    gtk::Settings::default()
        .map(|s| {
            s.is_gtk_application_prefer_dark_theme()
                || s.gtk_theme_name()
                    .map(|n| n.to_lowercase().contains("dark"))
                    .unwrap_or(false)
        })
        .unwrap_or(false)
}
