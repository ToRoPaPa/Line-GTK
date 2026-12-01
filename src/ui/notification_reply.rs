//! Reply from a desktop notification: its "Reply" button opens a small
//! composer window for that chat, so the main window and its open chat stay
//! as they are. Works on every desktop (no inline-reply support needed).
//!
//! Based on WindyWin/Line-GTK's notification replies
//! (src/ui/notification_reply.rs in TangerineNightmare/line-gtk-super).

use super::composer_input::ComposerInput;
use super::*;

pub(super) struct ReplyWindow {
    window: gtk::Window,
    composer: ComposerInput,
    error: gtk::Label,
    send: gtk::Button,
}

/// Open (or bring back) the reply window for a chat.
pub(super) fn open(state: &AppState, chat_mid: &str, title: &str, body: &str) {
    if let Some(existing) = state.reply_windows.borrow().get(chat_mid) {
        existing.window.present();
        return;
    }
    let window = gtk::Window::builder()
        .title(crate::i18n::tf("reply_to", &[("name", title)]))
        .default_width(380)
        .resizable(true)
        .build();
    let col = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_start(12)
        .margin_end(12)
        .margin_top(12)
        .margin_bottom(12)
        .build();
    col.append(
        &gtk::Label::builder()
            .label(title)
            .xalign(0.0)
            .css_classes(["heading"])
            .build(),
    );
    col.append(
        &gtk::Label::builder()
            .label(body)
            .xalign(0.0)
            .wrap(true)
            .lines(4)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["dim-label"])
            .build(),
    );
    let composer = ComposerInput::new();
    composer.set_placeholder_text(Some(&crate::i18n::t("type_message")));
    let send = gtk::Button::builder()
        .label(crate::i18n::t("send"))
        .css_classes(["suggested-action"])
        .valign(gtk::Align::End)
        .build();
    let row = gtk::Box::builder().spacing(8).build();
    row.append(&composer.root);
    row.append(&send);
    col.append(&row);
    let error = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .visible(false)
        .css_classes(["error"])
        .build();
    col.append(&error);
    window.set_child(Some(&col));

    let mid = chat_mid.to_string();
    let s = state.clone();
    let m = mid.clone();
    composer.connect_send(move || submit(&s, &m));
    let s = state.clone();
    let m = mid.clone();
    send.connect_clicked(move |_| submit(&s, &m));
    let keys = gtk::EventControllerKey::new();
    let w = window.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            w.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    let s = state.clone();
    let m = mid.clone();
    window.connect_close_request(move |_| {
        s.reply_windows.borrow_mut().remove(&m);
        glib::Propagation::Proceed
    });

    window.present();
    composer.view.grab_focus();
    state.reply_windows.borrow_mut().insert(
        mid,
        Rc::new(ReplyWindow {
            window,
            composer,
            error,
            send,
        }),
    );
}

fn submit(state: &AppState, chat_mid: &str) {
    let Some(ui) = state.reply_windows.borrow().get(chat_mid).cloned() else {
        return;
    };
    let text = ui.composer.text().trim().to_string();
    if text.is_empty() {
        return;
    }
    match state.sidecar.send_message(chat_mid, &text, None, &[]) {
        Ok(id) => {
            ui.send.set_sensitive(false);
            ui.error.set_visible(false);
            state.pending.borrow_mut().insert(
                id,
                Pending::NotificationReply {
                    chat_mid: chat_mid.to_string(),
                },
            );
        }
        Err(e) => show_error(state, chat_mid, &e.to_string()),
    }
}

/// The reply went out: close its window.
pub(super) fn sent(state: &AppState, chat_mid: &str) {
    let ui = state.reply_windows.borrow_mut().remove(chat_mid);
    if let Some(ui) = ui {
        ui.window.close();
    }
}

/// Keep the window and its text; say what went wrong.
pub(super) fn show_error(state: &AppState, chat_mid: &str, error: &str) {
    if let Some(ui) = state.reply_windows.borrow().get(chat_mid) {
        ui.send.set_sensitive(true);
        ui.error
            .set_text(&crate::i18n::tf("reply_failed", &[("error", error)]));
        ui.error.set_visible(true);
    }
}
