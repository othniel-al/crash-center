//! Jendela utama GTK3: sidebar, halaman Ringkasan / Laporan / Riwayat, tema.

mod pages;
mod tasks;
mod theme;
mod widgets;

use crash_center::collect;
use crash_center::demo;
use crash_center::model::{Incident, Report};
use crash_center::state::State;
use gtk::glib;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use widgets::{btn, dot, flow, hbox, icon, lbl, vbox, Icon};

const COMPACT_WIDTH: i32 = 760;
/// Lebar sidebar: penuh (default), hanya ikon, batas atas, dan ambang pindah ke mode ikon.
const SIDEBAR_FULL: i32 = 220;
const SIDEBAR_RAIL: i32 = 64;
const SIDEBAR_MAX: i32 = 340;
const SIDEBAR_SNAP: i32 = 140;
/// Jendela lebih sempit dari ini → sidebar otomatis jadi ikon saja.
const AUTO_RAIL_WIDTH: i32 = 960;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Summary,
    Reports,
    Actions,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Open,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HistFilter {
    All,
    Auto,
    Manual,
    Failed,
}

pub struct App {
    pub win: gtk::ApplicationWindow,
    pub provider: gtk::CssProvider,
    pub demo: bool,
    pub state: RefCell<State>,
    pub report: RefCell<Report>,
    pub scanning: Cell<bool>,
    pub busy: Cell<bool>,
    pub dark: Cell<bool>,
    pub compact: Cell<bool>,
    pub detail_open: Cell<bool>,
    pub page: Cell<Page>,
    pub filter: Cell<Filter>,
    pub hist_filter: Cell<HistFilter>,
    pub selected: RefCell<Option<String>>,
    pub visible: RefCell<Vec<Incident>>,
    pub building: Cell<bool>,
    pub done_steps: RefCell<HashSet<(String, usize)>>,

    pub sidebar: gtk::Box,
    pub root: gtk::Paned,
    pub side_card: gtk::Box,
    pub side_status_row: gtk::Box,
    pub side_toggle: gtk::Button,
    /// (tombol, baris isi, label) tiap item sidebar — untuk mode ikon saja.
    pub side_items: Vec<(gtk::Button, gtk::Box, gtk::Label)>,
    pub rail: Cell<bool>,
    pub last_full_w: Cell<i32>,
    pub auto_collapsed: Cell<bool>,
    pub snap_gen: Cell<u32>,
    pub top_nav: gtk::FlowBox,
    pub stack: gtk::Stack,
    pub nav: Vec<(Page, gtk::Button)>,
    pub nav_badge: gtk::Label,
    pub top_nav_badge: gtk::Label,
    pub side_dot: gtk::Box,
    pub side_title: gtk::Label,
    pub side_sub: gtk::Label,
    pub theme_btn: gtk::Button,

    pub summary_box: gtk::Box,
    pub list_pane: gtk::Box,
    pub detail_pane: gtk::Box,
    pub back_bar: gtk::Box,
    pub list_sub: gtk::Label,
    pub chips_box: gtk::FlowBox,
    pub list: gtk::ListBox,
    pub detail_body: gtk::Box,
    pub detail_footer: gtk::FlowBox,
    pub hist_box: gtk::Box,
}

/// Ukuran awal: 1180x740, tetapi tidak melebihi area kerja layar (di luar panel).
fn default_size() -> (i32, i32) {
    let work = gtk::gdk::Display::default()
        .and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)))
        .map(|m| m.workarea());
    match work {
        Some(w) => ((w.width() - 60).clamp(480, 1180), (w.height() - 90).clamp(420, 740)),
        None => (1100, 680),
    }
}

fn make_nav_button(text: &str, ic: Icon, badge: Option<&gtk::Label>) -> (gtk::Button, gtk::Box, gtk::Label) {
    let b = btn("", &["nav-item"]);
    if let Some(ch) = b.child() {
        b.remove(&ch);
    }
    let row = hbox(8);
    row.pack_start(&icon(ic, 18), false, false, 0);
    let t = lbl(text, &[]);
    t.set_ellipsize(gtk::pango::EllipsizeMode::End);
    row.pack_start(&t, false, false, 0);
    if let Some(bg) = badge {
        bg.set_valign(gtk::Align::Center);
        row.pack_end(bg, false, false, 0);
    }
    b.add(&row);
    (b, row, t)
}

pub fn build(app: &gtk::Application, demo_mode: bool) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    gtk::Window::set_default_icon_name("crash-center");

    let mut st = State::load();
    let now = chrono::Local::now().timestamp();
    if demo_mode {
        st.history = demo::history(now);
    }
    let dark = match st.theme.as_deref() {
        Some("dark") => true,
        Some("light") => false,
        _ => theme::system_prefers_dark(),
    };
    let provider = gtk::CssProvider::new();
    if let Some(screen) = gtk::gdk::Screen::default() {
        gtk::StyleContext::add_provider_for_screen(&screen, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    theme::apply(&provider, dark);

    let win = gtk::ApplicationWindow::new(app);
    let (dw, dh) = default_size();
    win.set_default_size(dw, dh);
    win.set_size_request(340, 360);
    win.style_context().add_class("cc-window");
    let header = gtk::HeaderBar::new();
    header.set_title(Some("Crash Center"));
    header.set_show_close_button(true);
    let theme_btn = btn("", &["btn-small"]);
    theme_btn.set_valign(gtk::Align::Center);
    header.pack_end(&theme_btn);
    win.set_titlebar(Some(&header));

    // ---- Sidebar & Top Nav ----
    let sidebar = vbox(4);
    sidebar.style_context().add_class("sidebar");
    sidebar.set_size_request(SIDEBAR_RAIL, -1);

    let top_nav = flow(4, 4, 2, 4);
    top_nav.style_context().add_class("top-nav");

    let mut side_items: Vec<(gtk::Button, gtk::Box, gtk::Label)> = Vec::new();
    let (side_toggle, tg_row, tg_lbl) = make_nav_button("Collapse menu", Icon::Menu, None);
    side_toggle.set_margin_bottom(8);
    sidebar.pack_start(&side_toggle, false, false, 0);
    side_items.push((side_toggle.clone(), tg_row, tg_lbl));

    let nav_badge = lbl("0", &["nav-badge"]);
    let top_nav_badge = lbl("0", &["nav-badge"]);
    let mut nav = Vec::new();
    for (page, text, short_text, ic) in [
        (Page::Summary, "Summary", "Summary", Icon::Grid),
        (Page::Reports, "Crash reports", "Reports", Icon::Warning),
        (Page::Actions, "Action needed", "Actions", Icon::Checklist),
        (Page::History, "Fix history", "History", Icon::Clock),
    ] {
        let (side_btn, side_row, side_lbl) =
            make_nav_button(text, ic, if page == Page::Actions { Some(&nav_badge) } else { None });
        sidebar.pack_start(&side_btn, false, false, 0);
        side_items.push((side_btn.clone(), side_row, side_lbl));
        nav.push((page, side_btn));

        let (top_btn, _, _) = make_nav_button(
            short_text,
            ic,
            if page == Page::Actions {
                Some(&top_nav_badge)
            } else {
                None
            },
        );
        top_nav.insert(&top_btn, -1);
        nav.push((page, top_btn));
    }
    sidebar.pack_start(&vbox(0), true, true, 0);
    let card = vbox(4);
    card.style_context().add_class("status-card");
    let side_dot = dot("dot-ok", false);
    let side_title = lbl("", &["status-title"]);
    side_title.set_line_wrap(true);
    let tr = hbox(8);
    tr.pack_start(&side_dot, false, false, 0);
    tr.pack_start(&side_title, true, true, 0);
    let side_sub = lbl("", &["small-muted"]);
    side_sub.set_line_wrap(true);
    card.pack_start(&tr, false, false, 0);
    card.pack_start(&side_sub, false, false, 0);
    sidebar.pack_start(&card, false, false, 0);

    // ---- Halaman ----
    let summary_box = vbox(0);
    summary_box.style_context().add_class("content");

    let list_pane = vbox(16);
    list_pane.style_context().add_class("list-pane");
    list_pane.set_size_request(220, -1);
    let lh = vbox(2);
    lh.pack_start(&lbl("Crash reports", &["list-title"]), false, false, 0);
    let list_sub = lbl("", &["small-muted"]);
    list_sub.set_line_wrap(true);
    lh.pack_start(&list_sub, false, false, 0);
    list_pane.pack_start(&lh, false, false, 0);
    let chips_box = flow(6, 8, 1, 3);
    list_pane.pack_start(&chips_box, false, false, 0);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.style_context().add_class("inc-list");
    let empty = lbl("No reports match this filter.", &["placeholder"]);
    empty.set_line_wrap(true);
    empty.show();
    list.set_placeholder(Some(&empty));
    list_pane.pack_start(&widgets::scrolled(&list), true, true, 0);

    let back_bar = hbox(8);
    back_bar.style_context().add_class("back-bar");
    let back_btn = btn("← Back to reports", &["btn-small"]);
    back_bar.pack_start(&back_btn, false, false, 0);

    let detail_body = vbox(0);
    detail_body.style_context().add_class("content");
    detail_body.set_margin_bottom(0);
    let detail_footer = flow(8, 12, 1, 2);
    detail_footer.style_context().add_class("footer");
    let detail_pane = vbox(0);
    detail_pane.pack_start(&back_bar, false, false, 0);
    detail_pane.pack_start(&widgets::scrolled(&detail_body), true, true, 0);
    detail_pane.pack_start(&detail_footer, false, false, 0);

    let reports = gtk::Paned::new(gtk::Orientation::Horizontal);
    reports.set_wide_handle(true);
    reports.pack1(&list_pane, false, true);
    reports.pack2(&detail_pane, true, true);
    reports.set_position(300);

    let hist_box = vbox(0);
    hist_box.style_context().add_class("content");

    let stack = gtk::Stack::new();
    stack.set_homogeneous(false);
    stack.add_named(&widgets::scrolled(&summary_box), "summary");
    stack.add_named(&reports, "reports");
    stack.add_named(&widgets::scrolled(&hist_box), "history");

    let main_vbox = vbox(0);
    main_vbox.pack_start(&top_nav, false, false, 0);
    main_vbox.pack_start(&stack, true, true, 0);

    // Sidebar dipisah dari konten dengan Paned: bisa digeser, dan jadi ikon saja bila sempit.
    let saved_w = st
        .sidebar_width
        .unwrap_or(SIDEBAR_FULL)
        .clamp(SIDEBAR_RAIL, SIDEBAR_MAX);
    let root = gtk::Paned::new(gtk::Orientation::Horizontal);
    root.style_context().add_class("side-paned");
    root.set_wide_handle(true);
    root.pack1(&sidebar, false, false);
    root.pack2(&main_vbox, true, false);
    root.set_position(saved_w);
    win.add(&root);

    let initial_compact = dw < COMPACT_WIDTH;
    let this = Rc::new(App {
        win: win.clone(),
        provider,
        demo: demo_mode,
        state: RefCell::new(st),
        report: RefCell::new(Report::default()),
        scanning: Cell::new(false),
        busy: Cell::new(false),
        dark: Cell::new(dark),
        compact: Cell::new(initial_compact),
        detail_open: Cell::new(false),
        page: Cell::new(Page::Summary),
        filter: Cell::new(Filter::All),
        hist_filter: Cell::new(HistFilter::All),
        selected: RefCell::new(None),
        visible: RefCell::new(Vec::new()),
        building: Cell::new(false),
        done_steps: RefCell::new(HashSet::new()),
        sidebar,
        root,
        side_card: card,
        side_status_row: tr,
        side_toggle,
        side_items,
        rail: Cell::new(saved_w < SIDEBAR_SNAP),
        last_full_w: Cell::new(if saved_w >= SIDEBAR_SNAP { saved_w } else { SIDEBAR_FULL }),
        auto_collapsed: Cell::new(false),
        snap_gen: Cell::new(0),
        top_nav,
        stack,
        nav,
        nav_badge,
        top_nav_badge,
        side_dot,
        side_title,
        side_sub,
        theme_btn,
        summary_box,
        list_pane,
        detail_pane,
        back_bar,
        list_sub,
        chips_box,
        list,
        detail_body,
        detail_footer,
        hist_box,
    });

    for (page, b) in &this.nav {
        let (a, p) = (this.clone(), *page);
        b.connect_clicked(move |_| a.goto(p));
    }
    {
        let a = this.clone();
        this.theme_btn.connect_clicked(move |_| a.toggle_theme());
    }
    {
        // Tombol menu: ciutkan ke ikon saja / lebarkan kembali.
        let a = this.clone();
        this.side_toggle.connect_clicked(move |_| {
            a.auto_collapsed.set(false);
            let target = if a.rail.get() {
                a.last_full_w.get() 
            } else { 
                SIDEBAR_RAIL 
            };
            a.root.set_position(target);
        });
    }
    {
        // Saat pegangan digeser: label tampil/hilang, lalu snap & simpan setelah berhenti.
        let a = this.clone();
        this.root.connect_notify_local(Some("position"), move |p, _| {
            let pos = p.position();
            if pos > SIDEBAR_MAX {
                p.set_position(SIDEBAR_MAX);
                return;
            }
            if pos < SIDEBAR_RAIL || a.compact.get() {
                return;
            }
            let rail = pos < SIDEBAR_SNAP;
            if rail != a.rail.get() {
                a.rail.set(rail);
                a.apply_sidebar_state();
            }
            let gen = a.snap_gen.get().wrapping_add(1);
            a.snap_gen.set(gen);
            let a2 = a.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
                if a2.snap_gen.get() != gen || a2.compact.get() {
                    return;
                }
                let pos = a2.root.position();
                if pos < SIDEBAR_SNAP && pos != SIDEBAR_RAIL {
                    a2.root.set_position(SIDEBAR_RAIL);
                    return;
                }
                if pos >= SIDEBAR_SNAP {
                    a2.last_full_w.set(pos);
                }
                if a2.state.borrow().sidebar_width != Some(pos) {
                    a2.state.borrow_mut().sidebar_width = Some(pos);
                    a2.persist();
                }
            });
        });
    }
    {
        let a = this.clone();
        back_btn.connect_clicked(move |_| {
            a.detail_open.set(false);
            a.update_reports_visibility();
        });
    }
    {
        let a = this.clone();
        this.list.connect_row_selected(move |_, row| {
            if a.building.get() {
                return;
            }
            let Some(row) = row else { return };
            let id = usize::try_from(row.index())
                .ok()
                .and_then(|i| a.visible.borrow().get(i).map(|x| x.id.clone()));
            if id.is_some() {
                *a.selected.borrow_mut() = id;
                a.detail_open.set(true);
                a.rebuild_detail();
                a.update_reports_visibility();
            }
        });
    }
    {
        let a = this.clone();
        this.list.connect_row_activated(move |_, _| {
            if a.building.get() {
                return;
            }
            if a.compact.get() {
                a.detail_open.set(true);
                a.update_reports_visibility();
            }
        });
    }
    {
        let a = this.clone();
        win.connect_size_allocate(move |_, alloc| {
            let compact = alloc.width() < COMPACT_WIDTH;
            if compact != a.compact.get() {
                a.compact.set(compact);
                let a2 = a.clone();
                glib::idle_add_local_once(move || a2.apply_responsive_layout());
            }
            // Jendela agak sempit → sidebar otomatis jadi ikon; kembali lebar saat jendela dilebarkan.
            let narrow = !compact && alloc.width() < AUTO_RAIL_WIDTH;
            if narrow && !a.rail.get() && !a.auto_collapsed.get() {
                a.auto_collapsed.set(true);
                let a2 = a.clone();
                glib::idle_add_local_once(move || a2.root.set_position(SIDEBAR_RAIL));
            } else if !narrow && !compact && a.auto_collapsed.get() {
                a.auto_collapsed.set(false);
                if a.rail.get() {
                    let a2 = a.clone();
                    glib::idle_add_local_once(move || a2.root.set_position(a2.last_full_w.get()));
                }
            }
        });
    }
    {
        // Pindai ulang saat jendela kembali fokus bila data sudah > 2 menit.
        let a = this.clone();
        win.connect_focus_in_event(move |_, _| {
            let age = chrono::Local::now().timestamp() - a.report.borrow().scanned_at;
            if age > 120 && !a.busy.get() {
                a.start_scan();
            }
            glib::Propagation::Proceed
        });
    }

    this.update_theme_button();
    win.show_all();
    this.apply_responsive_layout();
    this.apply_sidebar_state();
    this.goto(Page::Summary);
    this.refresh_all();
    this.start_scan();
}

impl App {
    /// Mode ikon saja (rail) vs sidebar penuh: sembunyikan label, tengahkan ikon, beri tooltip.
    pub fn apply_sidebar_state(&self) {
        let rail = self.rail.get();
        let ctx = self.sidebar.style_context();
        if rail {
            ctx.add_class("rail");
        } else {
            ctx.remove_class("rail");
        }
        let align = if rail { gtk::Align::Center } else { gtk::Align::Fill };
        for (b, row, l) in &self.side_items {
            l.set_visible(!rail);
            row.set_halign(align);
            let tip = l.text();
            b.set_tooltip_text(if rail { Some(tip.as_str()) } else { None });
        }
        self.side_toggle
            .set_tooltip_text(if rail { Some("Expand menu") } else { None });
        self.side_title.set_visible(!rail);
        self.side_sub.set_visible(!rail);
        self.side_status_row.set_halign(align);
        self.update_side_tooltip();
    }

    fn update_side_tooltip(&self) {
        if self.rail.get() {
            let tip = format!("{}\n{}", self.side_title.text(), self.side_sub.text());
            self.side_card.set_tooltip_text(Some(&tip));
        } else {
            self.side_card.set_tooltip_text(None);
        }
    }

    pub fn apply_responsive_layout(&self) {
        let compact = self.compact.get();
        let ctx = self.win.style_context();
        if compact {
            ctx.add_class("compact");
            self.sidebar.hide();
            self.top_nav.show();
            self.list_pane.set_size_request(-1, -1);
        } else {
            ctx.remove_class("compact");
            self.sidebar.show();
            self.apply_sidebar_state();
            // Kembalikan lebar sidebar yang diingat (posisi Paned bisa bergeser saat disembunyikan).
            let w = if self.rail.get() {
                SIDEBAR_RAIL 
            } else {
                self.last_full_w.get() 
            };
            let root = self.root.clone();
            glib::idle_add_local_once(move || root.set_position(w));
            self.top_nav.hide();
            self.list_pane.set_size_request(220, -1);
        }
        self.update_reports_visibility();
    }

    pub fn update_reports_visibility(&self) {
        if self.compact.get() {
            if self.detail_open.get() {
                self.list_pane.hide();
                self.detail_pane.show();
                self.back_bar.show();
            } else {
                self.list_pane.show();
                self.detail_pane.hide();
                self.back_bar.hide();
            }
        } else {
            self.list_pane.show();
            self.detail_pane.show();
            self.back_bar.hide();
        }
    }

    pub fn persist(&self) {
        if self.demo {
            return;
        }
        if let Err(e) = self.state.borrow().save() {
            eprintln!("Failed to save state: {e:#}");
        }
    }

    pub fn goto(self: &Rc<Self>, page: Page) {
        self.page.set(page);
        let child = match page {
            Page::Summary => "summary",
            Page::Reports | Page::Actions => "reports",
            Page::History => "history",
        };
        if page == Page::Actions {
            self.filter.set(Filter::Open);
        } else if page == Page::Reports && self.filter.get() == Filter::Open {
            self.filter.set(Filter::All);
        }
        self.stack.set_visible_child_name(child);
        for (p, b) in &self.nav {
            let ctx = b.style_context();
            if *p == page {
                ctx.add_class("active");
            } else {
                ctx.remove_class("active");
            }
        }
        if matches!(page, Page::Reports | Page::Actions) {
            self.rebuild_list();
            self.update_reports_visibility();
        }
    }

    pub fn open_incident(self: &Rc<Self>, id: &str) {
        *self.selected.borrow_mut() = Some(id.to_string());
        let resolved = self
            .report
            .borrow()
            .incidents
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.resolved)
            .unwrap_or(false);
        self.filter.set(if resolved { Filter::Done } else { Filter::All });
        self.detail_open.set(true);
        self.goto(Page::Reports);
    }

    pub fn refresh_all(self: &Rc<Self>) {
        let (open, status, sub) = {
            let r = self.report.borrow();
            (r.open_count(), r.status(), r.scanned_at)
        };
        let badge_txt = open.to_string();
        self.nav_badge.set_text(&badge_txt);
        self.nav_badge.set_visible(open > 0);
        self.top_nav_badge.set_text(&badge_txt);
        self.top_nav_badge.set_visible(open > 0);
        let (dot_class, title) = pages::status_style(status, open);
        let ctx = self.side_dot.style_context();
        for c in ["dot-ok", "dot-warn", "dot-crit"] {
            ctx.remove_class(c);
        }
        ctx.add_class(dot_class);
        self.side_title.set_text(&title);
        self.side_sub.set_text(&if sub == 0 {
            "Scanning…".to_string()
        } else {
            format!("Last scanned {}", crash_center::fmt::format_ts(sub).to_lowercase())
        });
        self.update_side_tooltip();
        self.build_summary();
        self.rebuild_list();
        self.build_history();
    }

    pub fn start_scan(self: &Rc<Self>) {
        if self.scanning.get() {
            return;
        }
        self.scanning.set(true);
        self.build_summary();
        let st = self.state.borrow().clone();
        let demo_mode = self.demo;
        let (tx, rx) = async_channel::bounded::<Report>(1);
        std::thread::spawn(move || {
            let r = if demo_mode {
                demo::report(chrono::Local::now().timestamp(), &st)
            } else {
                collect::scan(&st)
            };
            let _ = tx.send_blocking(r);
        });
        let this = self.clone();
        glib::spawn_future_local(async move {
            if let Ok(r) = rx.recv().await {
                *this.report.borrow_mut() = r;
            }
            this.scanning.set(false);
            this.refresh_all();
        });
    }

    /// Terapkan ulang status "selesai" pada laporan yang sudah ada (tanpa memindai ulang).
    pub fn reapply_state(self: &Rc<Self>) {
        let report = self.report.borrow().clone();
        let r = collect::finalize(
            report.incidents,
            report.health,
            report.scanned_at,
            report.warnings,
            &self.state.borrow(),
        );
        *self.report.borrow_mut() = r;
        self.refresh_all();
    }

    pub fn toggle_theme(self: &Rc<Self>) {
        let dark = !self.dark.get();
        self.dark.set(dark);
        self.state.borrow_mut().theme = Some(if dark { "dark" } else { "light" }.into());
        self.persist();
        theme::apply(&self.provider, dark);
        self.update_theme_button();
    }

    fn update_theme_button(&self) {
        self.theme_btn
            .set_label(if self.dark.get() { "Light mode" } else { "Dark mode" });
    }
}
