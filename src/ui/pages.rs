//! Isi halaman: Ringkasan, Laporan (daftar + detail), Riwayat.

use super::widgets::{btn, clear, dot, flow, hbox, icon, lbl, pill, vbox, wrap, Icon};
use super::{App, Filter, HistFilter};
use crash_center::fmt::{format_size, format_ts, format_uptime};
use crash_center::model::{is_event, Incident, Method, Severity, Status};
use gtk::prelude::*;
use std::rc::Rc;

pub fn status_style(status: Status, open: usize) -> (&'static str, String) {
    match status {
        Status::Healthy => ("dot-ok", "System healthy".into()),
        Status::Attention => ("dot-warn", format!("{open} items need attention")),
        Status::Critical => ("dot-crit", format!("{open} items need attention")),
    }
}

fn severity_pill(i: &Incident) -> gtk::Label {
    if i.resolved {
        return pill("Resolved", "pill-ok");
    }
    match i.severity {
        Severity::Critical => pill("Critical", "pill-crit"),
        Severity::Warning => pill("Warning", "pill-warn"),
        Severity::Task => pill("Task", "pill-task"),
    }
}

fn chip(text: &str, active: bool) -> gtk::Button {
    let b = btn(text, &["chip"]);
    if active {
        b.style_context().add_class("active");
    }
    b
}

fn metric(label: &str, value: &str, sub: &str, bar: Option<(f64, bool)>) -> gtk::Box {
    let b = vbox(0);
    b.style_context().add_class("card");
    b.style_context().add_class("metric");
    b.set_hexpand(true);
    let l1 = lbl(label, &["metric-label"]);
    l1.set_ellipsize(gtk::pango::EllipsizeMode::End);
    b.pack_start(&l1, false, false, 0);
    b.pack_start(&lbl(value, &["metric-value"]), false, false, 0);
    let l2 = lbl(sub, &["metric-label"]);
    l2.set_line_wrap(true);
    b.pack_start(&l2, false, false, 0);
    if let Some((frac, bad)) = bar {
        let p = gtk::ProgressBar::new();
        p.set_fraction(frac.clamp(0.0, 1.0));
        p.style_context().add_class(if bad { "bar-bad" } else { "bar-ok" });
        p.set_margin_top(12);
        b.pack_start(&p, false, false, 0);
    }
    b
}

fn incident_card(i: &Incident, with_chevron: bool) -> gtk::Box {
    let card = hbox(12);
    card.style_context().add_class("inc-card");
    let text = vbox(2);
    text.set_valign(gtk::Align::Center);
    text.set_hexpand(true);
    let title = lbl(&i.title, &["inc-title"]);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let sub = lbl(&format!("{} · {}", i.subtitle, format_ts(i.last_ts)), &["inc-sub"]);
    sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.pack_start(&title, false, false, 0);
    text.pack_start(&sub, false, false, 0);
    card.pack_start(&text, true, true, 0);
    card.pack_start(&severity_pill(i), false, false, 0);
    if with_chevron {
        card.pack_start(&icon(Icon::Chevron, 16), false, false, 0);
    }
    card
}

impl App {
    // ------------------------------------------------------------------ Ringkasan
    pub fn build_summary(self: &Rc<Self>) {
        clear(&self.summary_box);
        let r = self.report.borrow().clone();
        let now = chrono::Local::now().timestamp();
        let b = &self.summary_box;

        let head = hbox(12);
        let t = vbox(2);
        let pt = lbl("Summary", &["page-title"]);
        pt.set_line_wrap(true);
        t.pack_start(&pt, false, false, 0);
        let sub = if self.scanning.get() {
            "Scanning system…".to_string()
        } else if r.scanned_at == 0 {
            "Not scanned yet".to_string()
        } else {
            format!("Last scanned {}", format_ts(r.scanned_at).to_lowercase())
        };
        let ps = lbl(&sub, &["page-sub"]);
        ps.set_line_wrap(true);
        t.pack_start(&ps, false, false, 0);
        head.pack_start(&t, true, true, 0);
        let scan = btn("Rescan", &["btn-small"]);
        scan.set_valign(gtk::Align::Start);
        scan.set_sensitive(!self.scanning.get());
        let a = self.clone();
        scan.connect_clicked(move |_| a.start_scan());
        head.pack_end(&scan, false, false, 0);
        b.pack_start(&head, false, false, 0);

        // Kartu status
        let (dot_class, _) = status_style(r.status(), r.open_count());
        let hero = hbox(16);
        hero.style_context().add_class("card");
        hero.set_border_width(0);
        let inner = hbox(16);
        inner.set_border_width(20);
        inner.pack_start(&dot(dot_class, true), false, false, 0);
        let ht = vbox(2);
        let (headline, text) = match r.status() {
            Status::Healthy => (
                "System healthy".to_string(),
                "No issues detected in the last 30 days.".to_string(),
            ),
            _ => (
                "System needs attention".to_string(),
                format!(
                    "{} items need action and {} crashes occurred in the last 7 days.",
                    r.open_count(),
                    r.events_since(now - 7 * 86_400)
                ),
            ),
        };
        let htitle = lbl(&headline, &["hero-title"]);
        wrap(&htitle);
        ht.pack_start(&htitle, false, false, 0);
        let hl = lbl(&text, &["hero-text"]);
        wrap(&hl);
        ht.pack_start(&hl, false, false, 0);
        inner.pack_start(&ht, true, true, 0);
        hero.pack_start(&inner, true, true, 0);
        hero.set_margin_top(20);
        b.pack_start(&hero, false, false, 0);

        // Metrik
        let h = &r.health;
        let week = now - 7 * 86_400;
        let m = gtk::FlowBox::new();
        m.set_selection_mode(gtk::SelectionMode::None);
        m.set_homogeneous(true);
        m.set_min_children_per_line(1);
        m.set_max_children_per_line(4);
        m.set_row_spacing(12);
        m.set_column_spacing(12);
        m.set_can_focus(false);
        m.set_margin_top(16);
        m.insert(
            &metric(
                "7-day crashes",
                &r.events_since(week).to_string(),
                &format!("{} distinct apps", r.distinct_apps_since(week)),
                None,
            ),
            -1,
        );
        let crit = r.critical_count();
        m.insert(
            &metric(
                "Action needed",
                &r.open_count().to_string(),
                &if crit > 0 {
                    format!("{crit} critical")
                } else {
                    "None critical".into()
                },
                None,
            ),
            -1,
        );
        let disk_card = if h.disk_readonly {
            metric("Disk /", "Read-only", "System image (live/squashfs), not counted", None)
        } else {
            metric(
                "Disk /",
                &format!("{}%", h.disk_used_pct),
                &format!("{} free", format_size(h.disk_free_bytes)),
                Some((h.disk_used_pct as f64 / 100.0, h.disk_used_pct >= 85)),
            )
        };
        m.insert(&disk_card, -1);
        m.insert(
            &metric(
                "Memory",
                &format!("{}%", h.mem_used_pct),
                &format!("{} / {}", format_size(h.mem_used_bytes), format_size(h.mem_total_bytes)),
                Some((h.mem_used_pct as f64 / 100.0, h.mem_used_pct >= 90)),
            ),
            -1,
        );
        b.pack_start(&m, false, false, 0);
        if h.uptime_secs > 0 {
            let u = lbl(
                &format!("System uptime: {}", format_uptime(h.uptime_secs)),
                &["small-muted"],
            );
            u.set_line_wrap(true);
            u.set_margin_top(10);
            b.pack_start(&u, false, false, 0);
        }

        // Perlu tindakan
        let sec = lbl("ACTION NEEDED", &["section-label"]);
        sec.set_margin_top(24);
        sec.set_margin_bottom(10);
        b.pack_start(&sec, false, false, 0);
        let open: Vec<Incident> = r.open().take(3).cloned().collect();
        if open.is_empty() {
            let ph = lbl("All clear — nothing needs your attention.", &["placeholder"]);
            ph.set_line_wrap(true);
            b.pack_start(&ph, false, false, 0);
        }
        for i in open {
            let row = gtk::Button::new();
            row.style_context().add_class("row-btn");
            row.set_hexpand(true);
            row.add(&incident_card(&i, true));
            row.set_margin_bottom(8);
            let (a, id) = (self.clone(), i.id.clone());
            row.connect_clicked(move |_| a.open_incident(&id));
            b.pack_start(&row, false, false, 0);
        }
        for w in &r.warnings {
            let l = lbl(w, &["warn-text"]);
            wrap(&l);
            l.set_margin_top(12);
            b.pack_start(&l, false, false, 0);
        }
        b.show_all();
    }

    // ------------------------------------------------------------------ Laporan
    fn build_chips(self: &Rc<Self>) {
        clear(&self.chips_box);
        for (f, text) in [
            (Filter::All, "All"),
            (Filter::Open, "Action needed"),
            (Filter::Done, "Resolved"),
        ] {
            let c = chip(text, self.filter.get() == f);
            let a = self.clone();
            c.connect_clicked(move |_| {
                a.filter.set(f);
                a.rebuild_list();
            });
            self.chips_box.insert(&c, -1);
        }
        self.chips_box.show_all();
    }

    pub fn rebuild_list(self: &Rc<Self>) {
        self.build_chips();
        let vis: Vec<Incident> = self
            .report
            .borrow()
            .incidents
            .iter()
            .filter(|i| match self.filter.get() {
                Filter::All => true,
                Filter::Open => !i.resolved,
                Filter::Done => i.resolved,
            })
            .cloned()
            .collect();
        let total = self.report.borrow().incidents.len();
        self.list_sub.set_text(&format!("{} incidents · last 30 days", total));

        self.building.set(true);
        clear(&self.list);
        for i in &vis {
            let row = gtk::ListBoxRow::new();
            row.add(&incident_card(i, false));
            row.show_all();
            self.list.add(&row);
        }
        let sel = self.selected.borrow().clone();
        let idx = sel
            .and_then(|id| vis.iter().position(|i| i.id == id))
            .or(if vis.is_empty() { None } else { Some(0) });
        *self.visible.borrow_mut() = vis;
        match idx.and_then(|i| self.list.row_at_index(i as i32)) {
            Some(row) => {
                *self.selected.borrow_mut() = self.visible.borrow().get(idx.unwrap()).map(|i| i.id.clone());
                self.list.select_row(Some(&row));
            }
            None => *self.selected.borrow_mut() = None,
        }
        self.building.set(false);
        self.rebuild_detail();
    }

    pub fn rebuild_detail(self: &Rc<Self>) {
        clear(&self.detail_body);
        clear(&self.detail_footer);
        let sel = self.selected.borrow().clone();
        let inc = sel.and_then(|id| self.visible.borrow().iter().find(|i| i.id == id).cloned());
        let Some(i) = inc else {
            let ph = lbl(
                "Select a report to view details and remediation steps.",
                &["placeholder"],
            );
            ph.set_line_wrap(true);
            self.detail_body.pack_start(&ph, false, false, 0);
            self.detail_body.show_all();
            return;
        };
        let b = &self.detail_body;

        let top = hbox(10);
        top.pack_start(&severity_pill(&i), false, false, 0);
        let freq = if !is_event(&i.id) {
            "Current system state".to_string()
        } else if i.count > 1 {
            format!("Occurred {} times in 30 days", i.count)
        } else {
            "Occurred once in 30 days".to_string()
        };
        let freq_lbl = lbl(&freq, &["small-muted"]);
        freq_lbl.set_line_wrap(true);
        top.pack_start(&freq_lbl, true, true, 0);
        b.pack_start(&top, false, false, 0);

        let title = lbl(&i.title, &["detail-title"]);
        wrap(&title);
        title.set_margin_top(14);
        b.pack_start(&title, false, false, 0);

        let meta = flow(12, 24, 1, 3);
        meta.set_margin_top(20);
        let mut pairs = vec![("Last seen".to_string(), format_ts(i.last_ts))];
        pairs.extend(i.meta.iter().take(2).cloned());
        for (k, v) in pairs {
            let c = vbox(2);
            c.pack_start(&lbl(&k, &["meta-key"]), false, false, 0);
            let val = lbl(&v, &["meta-val"]);
            val.set_ellipsize(gtk::pango::EllipsizeMode::End);
            c.pack_start(&val, false, false, 0);
            meta.insert(&c, -1);
        }
        b.pack_start(&meta, false, false, 0);

        let s1 = lbl("LIKELY CAUSE", &["section-label"]);
        s1.set_margin_top(24);
        s1.set_margin_bottom(8);
        b.pack_start(&s1, false, false, 0);
        let cause = lbl(&i.cause, &["cause-text"]);
        wrap(&cause);
        b.pack_start(&cause, false, false, 0);

        let s2 = lbl("REMEDIATION STEPS", &["section-label"]);
        s2.set_margin_top(24);
        s2.set_margin_bottom(10);
        b.pack_start(&s2, false, false, 0);
        let steps = vbox(8);
        let done = self.done_steps.borrow();
        for (n, s) in i.steps.iter().enumerate() {
            let is_done = done.contains(&(i.id.clone(), n));
            let row = hbox(12);
            row.style_context().add_class("step-row");
            row.set_hexpand(true);
            if is_done {
                row.style_context().add_class("step-done");
            }
            let mark = if is_done {
                lbl("✓", &["step-check"])
            } else {
                lbl(&(n + 1).to_string(), &["step-num"])
            };
            mark.set_xalign(0.5);
            mark.set_yalign(0.5);
            mark.set_valign(gtk::Align::Center);
            mark.set_width_chars(2);
            row.pack_start(&mark, false, false, 0);
            let tv = vbox(4);
            let t = lbl(&s.text, &["step-text"]);
            wrap(&t);
            tv.pack_start(&t, false, false, 0);
            if let Some(a) = &s.action {
                let c = lbl(&a.display(), &["code"]);
                c.set_halign(gtk::Align::Start);
                c.set_selectable(true);
                // perintah panjang harus bisa dipatahkan agar jendela tidak melebar
                c.set_line_wrap(true);
                c.set_line_wrap_mode(gtk::pango::WrapMode::Char);
                c.set_max_width_chars(46);
                tv.pack_start(&c, false, false, 0);
            }
            row.pack_start(&tv, true, true, 0);
            if s.action.is_none() {
                let m = lbl("manual", &["tag-manual"]);
                m.set_valign(gtk::Align::Center);
                row.pack_end(&m, false, false, 0);
            }
            steps.pack_start(&row, false, false, 0);
        }
        b.pack_start(&steps, false, false, 0);
        b.show_all();

        // Footer tombol
        let f = &self.detail_footer;
        let has_auto = i.steps.iter().any(|s| s.action.is_some());
        if i.resolved {
            let reopen = btn("Reopen", &["btn-secondary"]);
            reopen.set_hexpand(true);
            let (a, inc) = (self.clone(), i.clone());
            reopen.connect_clicked(move |_| a.reopen(&inc));
            f.insert(&reopen, -1);
        } else {
            if has_auto {
                let run = btn("Run fix", &["btn-primary"]);
                run.set_hexpand(true);
                run.set_sensitive(!self.busy.get());
                let (a, inc) = (self.clone(), i.clone());
                run.connect_clicked(move |_| a.confirm_and_run(inc.clone()));
                f.insert(&run, -1);
            }
            let done_btn = btn("Mark resolved", &["btn-secondary"]);
            done_btn.set_hexpand(true);
            let (a, inc) = (self.clone(), i.clone());
            done_btn.connect_clicked(move |_| a.mark_done(&inc));
            f.insert(&done_btn, -1);
        }
        f.show_all();
    }

    // ------------------------------------------------------------------ Riwayat
    pub fn build_history(self: &Rc<Self>) {
        clear(&self.hist_box);
        let st = self.state.borrow().clone();
        let b = &self.hist_box;
        let total = st.history.len();
        let ok = st.history.iter().filter(|h| h.ok).count();
        let pt = lbl("Fix history", &["page-title"]);
        pt.set_line_wrap(true);
        b.pack_start(&pt, false, false, 0);
        let ps = lbl(
            &format!("{total} fixes · {ok} succeeded · {} failed", total - ok),
            &["page-sub"],
        );
        ps.set_line_wrap(true);
        b.pack_start(&ps, false, false, 0);

        let chips = flow(6, 8, 1, 4);
        chips.set_margin_top(20);
        chips.set_margin_bottom(16);
        for (f, text) in [
            (HistFilter::All, "All"),
            (HistFilter::Auto, "Auto"),
            (HistFilter::Manual, "Manual"),
            (HistFilter::Failed, "Failed"),
        ] {
            let c = chip(text, self.hist_filter.get() == f);
            let a = self.clone();
            c.connect_clicked(move |_| {
                a.hist_filter.set(f);
                a.build_history();
            });
            chips.insert(&c, -1);
        }
        b.pack_start(&chips, false, false, 0);

        let entries: Vec<_> = st
            .history
            .iter()
            .filter(|h| match self.hist_filter.get() {
                HistFilter::All => true,
                HistFilter::Auto => h.method == Method::Auto,
                HistFilter::Manual => h.method == Method::Manual,
                HistFilter::Failed => !h.ok,
            })
            .collect();
        if entries.is_empty() {
            let ph = lbl("No fix history yet.", &["placeholder"]);
            ph.set_line_wrap(true);
            b.pack_start(&ph, false, false, 0);
        } else {
            let card = vbox(0);
            card.style_context().add_class("card");
            for (n, h) in entries.iter().enumerate() {
                let row = hbox(12);
                row.style_context().add_class("hist-row");
                if n == 0 {
                    row.style_context().add_class("first");
                }
                let mark = if h.ok {
                    lbl("✓", &["hist-ok"])
                } else {
                    lbl("!", &["hist-fail"])
                };
                mark.set_xalign(0.5);
                mark.set_width_chars(2);
                mark.set_valign(gtk::Align::Center);
                row.pack_start(&mark, false, false, 0);
                let t = vbox(2);
                let title = lbl(&h.title, &["inc-title"]);
                title.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let detail = lbl(&h.detail, &["inc-sub"]);
                detail.set_ellipsize(gtk::pango::EllipsizeMode::End);
                t.pack_start(&title, false, false, 0);
                t.pack_start(&detail, false, false, 0);
                row.pack_start(&t, true, true, 0);
                let right = vbox(4);
                right.set_valign(gtk::Align::Center);
                let p = pill(
                    h.method.label(),
                    if h.method == Method::Auto {
                        "pill-auto"
                    } else {
                        "pill-manual"
                    },
                );
                p.set_halign(gtk::Align::End);
                let when = lbl(&format_ts(h.ts), &["small-muted"]);
                when.set_xalign(1.0);
                when.set_halign(gtk::Align::End);
                right.pack_start(&p, false, false, 0);
                right.pack_start(&when, false, false, 0);
                row.pack_end(&right, false, false, 0);
                card.pack_start(&row, false, false, 0);
            }
            b.pack_start(&card, false, false, 0);
        }
        b.show_all();
    }
}
