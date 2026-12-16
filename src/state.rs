//! Status yang disimpan per-pengguna: tema, insiden selesai, riwayat perbaikan.
//! Lokasi: `$XDG_DATA_HOME/crash-center/state.json` (default `~/.local/share/...`).

use crate::model::HistoryEntry;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

const MAX_HISTORY: usize = 500;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct State {
    /// "light" | "dark" | kosong = ikuti sistem
    pub theme: Option<String>,
    /// id insiden → waktu ditandai selesai
    pub resolved: HashMap<String, i64>,
    pub history: Vec<HistoryEntry>,
    /// Lebar sidebar terakhir (px); nilai kecil = mode ikon saja.
    pub sidebar_width: Option<i32>,
}

pub fn state_path() -> PathBuf {
    if let Some(p) = std::env::var_os("CRASH_CENTER_STATE") {
        return p.into();
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("crash-center/state.json")
}

impl State {
    pub fn load() -> Self {
        Self::load_from(&state_path())
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&state_path())
    }

    pub fn save_to(&self, path: &std::path::Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("membuat {}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn mark_resolved(&mut self, id: &str, ts: i64) {
        self.resolved.insert(id.to_string(), ts);
    }

    pub fn push_history(&mut self, entry: HistoryEntry) {
        self.history.insert(0, entry);
        self.history.truncate(MAX_HISTORY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Method;

    #[test]
    fn roundtrip_and_cap() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a/state.json");
        let mut s = State {
            theme: Some("dark".into()),
            ..State::default()
        };
        s.mark_resolved("crash:x", 10);
        for i in 0..600 {
            s.push_history(HistoryEntry {
                ts: i,
                incident_id: "x".into(),
                title: "t".into(),
                detail: "d".into(),
                method: Method::Manual,
                ok: true,
            });
        }
        s.save_to(&p).unwrap();
        let l = State::load_from(&p);
        assert_eq!(l.theme.as_deref(), Some("dark"));
        assert_eq!(l.resolved["crash:x"], 10);
        assert_eq!(l.history.len(), 500);
        assert_eq!(l.history[0].ts, 599);
    }

    #[test]
    fn missing_or_corrupt_is_default() {
        assert!(State::load_from(std::path::Path::new("/nonexistent/s.json"))
            .history
            .is_empty());
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.json");
        std::fs::write(&p, "{rusak").unwrap();
        assert!(State::load_from(&p).resolved.is_empty());
    }
}
