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
use widgets::{btn, dot, hbox, icon, lbl, vbox, Icon};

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
    pub page: Cell<Page>,
    pub filter: Cell<Filter>,
    pub hist_filter: Cell<HistFilter>,
    pub selected: RefCell<Option<String>>,
    pub visible: RefCell<Vec<Incident>>,
    pub building: Cell<bool>,
    pub done_steps: RefCell<HashSet<(String, usize)>>,

    pub stack: gtk::Stack,
    pub nav: Vec<(Page, gtk::Button)>,
    pub nav_badge: gtk::Label,
    pub side_dot: gtk::Box,
    pub side_title: gtk::Label,
    pub side_sub: gtk::Label,
    pub theme_btn: gtk::Button,

    pub summary_box: gtk::Box,
    pub list_sub: gtk::Label,
    pub chips_box: gtk::Box,
    pub list: gtk::ListBox,
    pub detail_body: gtk::Box,
    pub detail_footer: gtk::Box,
    pub hist_box: gtk::Box,
}

/// Ukuran awal: 1180x740, tetapi tidak melebihi area kerja layar (di luar panel).
fn default_size() -> (i32, i32) {
    let work = gtk::gdk::Display::default()
        .and_then(|d| d.primary_monitor().or_else(|| d.monitor(0)))
        .map(|m| m.workarea());
    match work {
        Some(w) => ((w.width() - 60).clamp(640, 1180), (w.height() - 90).clamp(420, 740)),
        None => (1100, 680),
    }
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
    win.style_context().add_class("cc-window");
    let header = gtk::HeaderBar::new();
    header.set_title(Some("Crash Center"));
    header.set_show_close_button(true);
    let theme_btn = btn("", &["btn-small"]);
    theme_btn.set_valign(gtk::Align::Center);
    header.pack_end(&theme_btn);
    win.set_titlebar(Some(&header));

    // ---- Sidebar ----
    let sidebar = vbox(4);
    sidebar.style_context().add_class("sidebar");
    sidebar.set_size_request(220, -1);
    let nav_badge = lbl("0", &["nav-badge"]);
    let mut nav = Vec::new();
    for (page, text, ic) in [
        (Page::Summary, "Ringkasan", Icon::Grid),
        (Page::Reports, "Laporan crash", Icon::Warning),
        (Page::Actions, "Perlu tindakan", Icon::Checklist),
        (Page::History, "Riwayat perbaikan", Icon::Clock),
    ] {
        let b = btn("", &["nav-item"]);
        b.remove(&b.child().unwrap());
        let row = hbox(10);
        row.pack_start(&icon(ic, 18), false, false, 0);
        row.pack_start(&lbl(text, &[]), false, false, 0);
        if page == Page::Actions {
            nav_badge.set_valign(gtk::Align::Center);
            row.pack_end(&nav_badge, false, false, 0);
        }
        b.add(&row);
        sidebar.pack_start(&b, false, false, 0);
        nav.push((page, b));
    }
    sidebar.pack_start(&vbox(0), true, true, 0);
    let card = vbox(4);
    card.style_context().add_class("status-card");
    let side_dot = dot("dot-ok", false);
    let side_title = lbl("", &["status-title"]);
    let tr = hbox(8);
    tr.pack_start(&side_dot, false, false, 0);
    tr.pack_start(&side_title, false, false, 0);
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
    list_pane.set_size_request(340, -1);
    let lh = vbox(2);
    lh.pack_start(&lbl("Laporan crash", &["list-title"]), false, false, 0);
    let list_sub = lbl("", &["small-muted"]);
    lh.pack_start(&list_sub, false, false, 0);
    list_pane.pack_start(&lh, false, false, 0);
    let chips_box = hbox(8);
    list_pane.pack_start(&chips_box, false, false, 0);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.style_context().add_class("inc-list");
    let empty = lbl("Tidak ada laporan di filter ini.", &["placeholder"]);
    empty.show();
    list.set_placeholder(Some(&empty));
    list_pane.pack_start(&widgets::scrolled(&list), true, true, 0);

    let detail_body = vbox(0);
    detail_body.style_context().add_class("content");
    detail_body.set_margin_bottom(0);
    let detail_footer = hbox(12);
    detail_footer.style_context().add_class("footer");
    let detail_pane = vbox(0);
    detail_pane.pack_start(&widgets::scrolled(&detail_body), true, true, 0);
    detail_pane.pack_start(&detail_footer, false, false, 0);
    let reports = hbox(0);
    reports.pack_start(&list_pane, false, false, 0);
    reports.pack_start(&detail_pane, true, true, 0);

    let hist_box = vbox(0);
    hist_box.style_context().add_class("content");

    let stack = gtk::Stack::new();
    stack.set_homogeneous(true); // ukuran jendela tetap saat berpindah halaman
    stack.add_named(&widgets::scrolled(&summary_box), "summary");
    stack.add_named(&reports, "reports");
    stack.add_named(&widgets::scrolled(&hist_box), "history");

    let root = hbox(0);
    root.pack_start(&sidebar, false, false, 0);
    root.pack_start(&stack, true, true, 0);
    win.add(&root);

    let this = Rc::new(App {
        win: win.clone(),
        provider,
        demo: demo_mode,
        state: RefCell::new(st),
        report: RefCell::new(Report::default()),
        scanning: Cell::new(false),
        busy: Cell::new(false),
        dark: Cell::new(dark),
        page: Cell::new(Page::Summary),
        filter: Cell::new(Filter::All),
        hist_filter: Cell::new(HistFilter::All),
        selected: RefCell::new(None),
        visible: RefCell::new(Vec::new()),
        building: Cell::new(false),
        done_steps: RefCell::new(HashSet::new()),
        stack,
        nav,
        nav_badge,
        side_dot,
        side_title,
        side_sub,
        theme_btn,
        summary_box,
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
                a.rebuild_detail();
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
    this.goto(Page::Summary);
    this.refresh_all();
    this.start_scan();
}

impl App {
    pub fn persist(&self) {
        if self.demo {
            return;
        }
        if let Err(e) = self.state.borrow().save() {
            eprintln!("Gagal menyimpan status: {e:#}");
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
        self.goto(Page::Reports);
    }

    pub fn refresh_all(self: &Rc<Self>) {
        let (open, status, sub) = {
            let r = self.report.borrow();
            (r.open_count(), r.status(), r.scanned_at)
        };
        self.nav_badge.set_text(&open.to_string());
        self.nav_badge.set_visible(open > 0);
        let (dot_class, title) = pages::status_style(status, open);
        let ctx = self.side_dot.style_context();
        for c in ["dot-ok", "dot-warn", "dot-crit"] {
            ctx.remove_class(c);
        }
        ctx.add_class(dot_class);
        self.side_title.set_text(&title);
        self.side_sub.set_text(&if sub == 0 {
            "Memindai…".to_string()
        } else {
            format!("Dipindai terakhir {}", crash_center::fmt::format_ts(sub).to_lowercase())
        });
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
            .set_label(if self.dark.get() { "Mode terang" } else { "Mode gelap" });
    }
}
