//! Menjalankan langkah perbaikan, menandai selesai, dan dialog terkait.

use super::widgets::{hbox, lbl, vbox};
use super::App;
use crash_center::actions::Action;
use crash_center::model::{HistoryEntry, Incident, Method, Step};
use gtk::glib;
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

enum TaskEvent {
    Status(String),
    Step {
        idx: usize,
        step: Step,
        res: Result<String, String>,
    },
    Finished,
}

fn dismiss(w: &impl IsA<gtk::Widget>) {
    // SAFETY: widget tidak dipakai lagi setelah ini.
    unsafe { w.destroy() };
}

fn message(win: &gtk::ApplicationWindow, kind: gtk::MessageType, title: &str, text: &str) {
    let d = gtk::MessageDialog::new(Some(win), gtk::DialogFlags::MODAL, kind, gtk::ButtonsType::Close, title);
    d.set_secondary_text(Some(text));
    d.connect_response(|d, _| dismiss(d));
    d.show();
}

impl App {
    pub fn confirm_and_run(self: &Rc<Self>, inc: Incident) {
        if self.busy.get() {
            return;
        }
        let actions: Vec<&Action> = inc.steps.iter().filter_map(|s| s.action.as_ref()).collect();
        let manual = inc.steps.iter().filter(|s| s.action.is_none()).count();
        let privileged = actions
            .iter()
            .any(|a| a.privileged() && !matches!(a, Action::RestartPanel | Action::RestartWm));
        let mut body = String::from("Perintah yang akan dijalankan berurutan:\n");
        for a in &actions {
            body.push_str(&format!("  • {}\n", a.display()));
        }
        if privileged {
            body.push_str("\nAkan diminta kata sandi administrator.");
        }
        if manual > 0 {
            body.push_str(&format!("\n{manual} langkah manual perlu Anda lakukan sendiri."));
        }
        if actions.iter().any(|a| matches!(a, Action::Reboot)) {
            body.push_str("\n\nKomputer akan restart. Simpan pekerjaan Anda dulu.");
        }
        let dlg = gtk::MessageDialog::new(
            Some(&self.win),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Question,
            gtk::ButtonsType::None,
            &format!("Jalankan perbaikan untuk “{}”?", inc.title),
        );
        dlg.set_secondary_text(Some(&body));
        dlg.add_button("Batal", gtk::ResponseType::Cancel);
        let go = dlg.add_button("Jalankan", gtk::ResponseType::Accept);
        go.style_context().add_class("suggested-action");
        let this = self.clone();
        dlg.connect_response(move |d, resp| {
            dismiss(d);
            if resp == gtk::ResponseType::Accept {
                this.run_steps(inc.clone());
            }
        });
        dlg.show();
    }

    fn run_steps(self: &Rc<Self>, inc: Incident) {
        self.busy.set(true);
        self.rebuild_detail();

        let dlg = gtk::Dialog::new();
        dlg.set_transient_for(Some(&self.win));
        dlg.set_modal(true);
        dlg.set_title("Menjalankan perbaikan");
        dlg.set_resizable(false);
        dlg.set_deletable(false);
        let finished = Rc::new(Cell::new(false));
        {
            let f = finished.clone();
            dlg.connect_delete_event(move |_, _| {
                if f.get() {
                    glib::Propagation::Proceed
                } else {
                    glib::Propagation::Stop
                }
            });
        }
        let content = hbox(16);
        content.set_border_width(24);
        let spinner = gtk::Spinner::new();
        spinner.set_size_request(36, 36);
        spinner.start();
        let texts = vbox(4);
        texts.pack_start(&lbl("Menjalankan perbaikan…", &["progress-title"]), false, false, 0);
        let status = lbl("Memulai…", &["progress-status"]);
        status.set_width_chars(40);
        status.set_ellipsize(gtk::pango::EllipsizeMode::End);
        texts.pack_start(&status, false, false, 0);
        content.pack_start(&spinner, false, false, 0);
        content.pack_start(&texts, true, true, 0);
        dlg.content_area().add(&content);
        dlg.show_all();

        let steps: Vec<(usize, Step)> = inc
            .steps
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, s)| s.action.is_some())
            .collect();
        let (tx, rx) = async_channel::unbounded::<TaskEvent>();
        let n = steps.len();
        std::thread::spawn(move || {
            for (k, (idx, step)) in steps.into_iter().enumerate() {
                let _ = tx.send_blocking(TaskEvent::Status(format!("Langkah {}/{}: {}", k + 1, n, step.text)));
                let res = step
                    .action
                    .as_ref()
                    .map(|a| a.run().map_err(|e| format!("{e:#}")))
                    .unwrap_or(Ok(String::new()));
                let failed = res.is_err();
                let _ = tx.send_blocking(TaskEvent::Step { idx, step, res });
                if failed {
                    break;
                }
            }
            let _ = tx.send_blocking(TaskEvent::Finished);
        });

        let this = self.clone();
        glib::spawn_future_local(async move {
            let mut results: Vec<(usize, Step, Result<String, String>)> = Vec::new();
            while let Ok(ev) = rx.recv().await {
                match ev {
                    TaskEvent::Status(s) => status.set_text(&s),
                    TaskEvent::Step { idx, step, res } => results.push((idx, step, res)),
                    TaskEvent::Finished => break,
                }
            }
            finished.set(true);
            dismiss(&dlg);
            this.busy.set(false);
            this.finish_run(&inc, results);
        });
    }

    fn finish_run(self: &Rc<Self>, inc: &Incident, results: Vec<(usize, Step, Result<String, String>)>) {
        let now = chrono::Local::now().timestamp();
        let all_ok = !results.is_empty() && results.iter().all(|(_, _, r)| r.is_ok());
        {
            let mut st = self.state.borrow_mut();
            let mut done = self.done_steps.borrow_mut();
            for (idx, step, res) in &results {
                if res.is_ok() {
                    done.insert((inc.id.clone(), *idx));
                }
                let cmd = step.action.as_ref().map(|a| a.display()).unwrap_or_default();
                st.push_history(HistoryEntry {
                    ts: now,
                    incident_id: inc.id.clone(),
                    title: step.text.clone(),
                    detail: match res {
                        Ok(_) => cmd,
                        Err(e) => e.clone(),
                    },
                    method: Method::Auto,
                    ok: res.is_ok(),
                });
            }
            if all_ok {
                st.mark_resolved(&inc.id, now);
            }
        }
        self.persist();
        self.reapply_state();

        if all_ok {
            let manual = inc.steps.iter().filter(|s| s.action.is_none()).count();
            let extra = if manual > 0 {
                format!("\n\nMasih ada {manual} langkah manual yang perlu Anda lakukan.")
            } else {
                String::new()
            };
            message(
                &self.win,
                gtk::MessageType::Info,
                "Perbaikan selesai",
                &format!("Semua langkah otomatis berhasil.{extra}"),
            );
            self.start_scan();
        } else if let Some((_, step, Err(e))) = results.iter().find(|(_, _, r)| r.is_err()) {
            message(
                &self.win,
                gtk::MessageType::Error,
                "Perbaikan gagal",
                &format!("Langkah “{}” gagal:\n{e}", step.text),
            );
        }
    }

    pub fn mark_done(self: &Rc<Self>, inc: &Incident) {
        let now = chrono::Local::now().timestamp();
        {
            let mut st = self.state.borrow_mut();
            st.mark_resolved(&inc.id, now.max(inc.last_ts));
            st.push_history(HistoryEntry {
                ts: now,
                incident_id: inc.id.clone(),
                title: format!("{}: ditandai selesai", inc.title),
                detail: "Ditandai selesai secara manual".into(),
                method: Method::Manual,
                ok: true,
            });
        }
        self.persist();
        self.reapply_state();
    }

    pub fn reopen(self: &Rc<Self>, inc: &Incident) {
        self.state.borrow_mut().resolved.remove(&inc.id);
        self.persist();
        self.reapply_state();
    }
}
