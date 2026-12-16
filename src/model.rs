use crate::actions::Action;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Critical,
    Warning,
    Task,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Critical => "Kritis",
            Severity::Warning => "Peringatan",
            Severity::Task => "Tugas",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub text: String,
    /// Jika ada, langkah ini bisa dijalankan otomatis oleh aplikasi.
    pub action: Option<Action>,
}

impl Step {
    pub fn manual(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            action: None,
        }
    }
    pub fn auto(text: impl Into<String>, action: Action) -> Self {
        Self {
            text: text.into(),
            action: Some(action),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incident {
    /// ID stabil, mis. `crash:xfce4-panel`, `disk:root`.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub severity: Severity,
    pub count: u32,
    pub first_ts: i64,
    pub last_ts: i64,
    /// Pasangan label/nilai untuk panel detail (mis. Sinyal, Sumber).
    pub meta: Vec<(String, String)>,
    pub cause: String,
    pub steps: Vec<Step>,
    /// Sudah ditandai selesai (dan belum terjadi lagi sesudahnya).
    pub resolved: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub disk_used_pct: u8,
    pub disk_free_bytes: u64,
    /// "/" adalah image read-only (live ISO/squashfs) — penuh 100% itu normal.
    pub disk_readonly: bool,
    pub mem_used_pct: u8,
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub uptime_secs: u64,
    pub reboot_required: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub incidents: Vec<Incident>,
    pub health: Health,
    pub scanned_at: i64,
    /// Catatan non-fatal (mis. journal tidak bisa dibaca).
    pub warnings: Vec<String>,
}

impl Report {
    pub fn open(&self) -> impl Iterator<Item = &Incident> {
        self.incidents.iter().filter(|i| !i.resolved)
    }
    pub fn open_count(&self) -> usize {
        self.open().count()
    }
    pub fn critical_count(&self) -> usize {
        self.open().filter(|i| i.severity == Severity::Critical).count()
    }
    /// Jumlah kejadian crash dalam N hari terakhir (hanya insiden jenis crash/oom/gpu).
    pub fn events_since(&self, since_ts: i64) -> u32 {
        self.incidents
            .iter()
            .filter(|i| i.last_ts >= since_ts && is_event(&i.id))
            .map(|i| i.count)
            .sum()
    }
    pub fn distinct_apps_since(&self, since_ts: i64) -> usize {
        self.incidents
            .iter()
            .filter(|i| i.last_ts >= since_ts && is_event(&i.id))
            .count()
    }
    pub fn status(&self) -> Status {
        if self.critical_count() > 0 {
            Status::Critical
        } else if self.open_count() > 0 {
            Status::Attention
        } else {
            Status::Healthy
        }
    }
}

/// Insiden berbasis kejadian (bukan kondisi sistem yang persisten).
pub fn is_event(id: &str) -> bool {
    id.starts_with("crash:") || id.starts_with("oom:") || id.starts_with("gpu:")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Healthy,
    Attention,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    Auto,
    Manual,
}

impl Method {
    pub fn label(self) -> &'static str {
        match self {
            Method::Auto => "Otomatis",
            Method::Manual => "Manual",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub ts: i64,
    pub incident_id: String,
    pub title: String,
    pub detail: String,
    pub method: Method,
    pub ok: bool,
}
