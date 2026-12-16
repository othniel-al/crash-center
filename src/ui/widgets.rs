//! Widget kecil yang dipakai ulang: label, tombol, lencana, ikon Cairo.

use gtk::glib;
use gtk::prelude::*;

pub fn lbl(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes {
        l.style_context().add_class(c);
    }
    l
}

pub fn wrap(l: &gtk::Label) {
    l.set_line_wrap(true);
    l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    l.set_max_width_chars(60);
}

pub fn btn(text: &str, classes: &[&str]) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    for c in classes {
        b.style_context().add_class(c);
    }
    b
}

pub fn pill(text: &str, class: &str) -> gtk::Label {
    let l = lbl(text, &["pill", class]);
    l.set_valign(gtk::Align::Center);
    l
}

pub fn vbox(gap: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, gap)
}

pub fn hbox(gap: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, gap)
}

pub fn flow(row_gap: i32, col_gap: i32, min_per_line: u32, max_per_line: u32) -> gtk::FlowBox {
    let f = gtk::FlowBox::new();
    f.set_selection_mode(gtk::SelectionMode::None);
    f.set_homogeneous(false);
    f.set_min_children_per_line(min_per_line);
    f.set_max_children_per_line(max_per_line);
    f.set_row_spacing(row_gap as u32);
    f.set_column_spacing(col_gap as u32);
    f.set_can_focus(false);
    f
}

pub fn clear(c: &impl IsA<gtk::Container>) {
    for child in c.children() {
        c.remove(&child);
    }
}

pub fn dot(class: &str, big: bool) -> gtk::Box {
    let b = hbox(0);
    b.set_valign(gtk::Align::Center);
    b.set_halign(gtk::Align::Center);
    let ctx = b.style_context();
    ctx.add_class("dot");
    ctx.add_class(class);
    if big {
        ctx.add_class("dot-big");
    }
    b
}

pub fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let s = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .propagate_natural_width(false)
        .vexpand(true)
        .hexpand(true)
        .build();
    s.add(child);
    s
}

#[derive(Clone, Copy)]
pub enum Icon {
    Grid,
    Warning,
    Checklist,
    Clock,
    Chevron,
    Menu,
}

/// Ikon digambar dengan Cairo memakai warna teks widget (mengikuti tema).
pub fn icon(kind: Icon, size: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(size, size);
    area.set_valign(gtk::Align::Center);
    area.connect_draw(move |w, cr| {
        let c = w.style_context().color(w.state_flags());
        cr.set_source_rgba(c.red(), c.green(), c.blue(), c.alpha());
        cr.set_line_width(1.8);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        let s = w.allocated_width().min(w.allocated_height()) as f64;
        let u = s / 24.0; // koordinat desain 24x24
        let p = |x: f64, y: f64| (x * u, y * u);
        let rr = |cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64| {
            let r = 1.6 * u;
            let (x, y, w, h) = (x * u, y * u, w * u, h * u);
            cr.new_sub_path();
            cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
            cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
            cr.arc(x + r, y + h - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
            cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
            cr.close_path();
        };
        match kind {
            Icon::Grid => {
                for (x, y) in [(3.5, 3.5), (13.5, 3.5), (3.5, 13.5), (13.5, 13.5)] {
                    rr(cr, x, y, 7.0, 7.0);
                    let _ = cr.stroke();
                }
            }
            Icon::Warning => {
                let (a, b, c2) = (p(12.0, 3.5), p(21.5, 20.0), p(2.5, 20.0));
                cr.move_to(a.0, a.1);
                cr.line_to(b.0, b.1);
                cr.line_to(c2.0, c2.1);
                cr.close_path();
                let _ = cr.stroke();
                let (a, b) = (p(12.0, 10.0), p(12.0, 14.5));
                cr.move_to(a.0, a.1);
                cr.line_to(b.0, b.1);
                let _ = cr.stroke();
                let d = p(12.0, 17.3);
                cr.arc(d.0, d.1, 0.4 * u, 0.0, std::f64::consts::TAU);
                let _ = cr.stroke();
            }
            Icon::Checklist => {
                for y in [6.0, 12.0, 18.0] {
                    let (a, b) = (p(10.0, y), p(21.0, y));
                    cr.move_to(a.0, a.1);
                    cr.line_to(b.0, b.1);
                    let _ = cr.stroke();
                    let (a, b, c2) = (p(3.5, y), p(5.0, y + 1.3), p(7.2, y - 1.5));
                    cr.move_to(a.0, a.1);
                    cr.line_to(b.0, b.1);
                    cr.line_to(c2.0, c2.1);
                    let _ = cr.stroke();
                }
            }
            Icon::Clock => {
                let c0 = p(12.0, 12.0);
                cr.arc(c0.0, c0.1, 9.0 * u, 0.0, std::f64::consts::TAU);
                let _ = cr.stroke();
                let (a, b, c2) = (p(12.0, 7.0), p(12.0, 12.0), p(15.0, 14.0));
                cr.move_to(a.0, a.1);
                cr.line_to(b.0, b.1);
                cr.line_to(c2.0, c2.1);
                let _ = cr.stroke();
            }
            Icon::Menu => {
                for y in [6.0, 12.0, 18.0] {
                    let (a, b) = (p(4.0, y), p(20.0, y));
                    cr.move_to(a.0, a.1);
                    cr.line_to(b.0, b.1);
                    let _ = cr.stroke();
                }
            }
            Icon::Chevron => {
                let (a, b, c2) = (p(9.0, 6.0), p(15.0, 12.0), p(9.0, 18.0));
                cr.move_to(a.0, a.1);
                cr.line_to(b.0, b.1);
                cr.line_to(c2.0, c2.1);
                let _ = cr.stroke();
            }
        }
        glib::Propagation::Proceed
    });
    area
}
