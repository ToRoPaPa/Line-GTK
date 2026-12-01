//! Find in the open chat (Ctrl+F): searches the messages loaded in the
//! thread, newest first. Enter goes to the next (older) match, Shift+Enter
//! back, Esc closes.
//!
//! Based on WindyWin/Line-GTK's in-chat search (src/ui/message_search.rs in
//! TangerineNightmare/line-gtk-super), limited to the loaded thread; scroll
//! up to load older messages and search again.

use super::*;

pub(super) struct SearchUi {
    pub bar: gtk::SearchBar,
    pub entry: gtk::SearchEntry,
    pub count: gtk::Label,
    /// Matching message ids, newest first, and the one shown.
    hits: RefCell<Vec<String>>,
    index: RefCell<usize>,
}

impl SearchUi {
    pub(super) fn new() -> Self {
        let entry = gtk::SearchEntry::builder().hexpand(true).build();
        let count = gtk::Label::builder()
            .css_classes(["caption", "dim-label"])
            .width_chars(6)
            .build();
        let prev = gtk::Button::builder()
            .icon_name("go-down-symbolic")
            .css_classes(["flat", "circular"])
            .build();
        let next = gtk::Button::builder()
            .icon_name("go-up-symbolic")
            .css_classes(["flat", "circular"])
            .build();
        let row = gtk::Box::builder().spacing(6).build();
        row.append(&entry);
        row.append(&count);
        row.append(&next);
        row.append(&prev);
        let bar = gtk::SearchBar::builder()
            .child(&row)
            .show_close_button(true)
            .build();
        bar.connect_entry(&entry);
        let ui = Self {
            bar,
            entry,
            count,
            hits: RefCell::new(Vec::new()),
            index: RefCell::new(0),
        };
        // Buttons are wired in `wire`, which has the app state.
        ui.bar.set_widget_name("line-msg-search");
        next.set_widget_name("older");
        prev.set_widget_name("newer");
        ui
    }
}

pub(super) fn wire(state: &AppState, search_btn: &gtk::Button) {
    let ui = &state.msg_search;
    let s = state.clone();
    ui.entry.connect_search_changed(move |_| run(&s));
    let s = state.clone();
    ui.entry.connect_activate(move |_| step(&s, 1));
    let s = state.clone();
    ui.entry.connect_next_match(move |_| step(&s, 1));
    let s = state.clone();
    ui.entry.connect_previous_match(move |_| step(&s, -1));
    let s = state.clone();
    ui.entry.connect_stop_search(move |_| close(&s));
    // Shift+Enter: previous match.
    let keys = gtk::EventControllerKey::new();
    let s = state.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        let enter = key == gdk::Key::Return || key == gdk::Key::KP_Enter;
        if enter && mods.contains(gdk::ModifierType::SHIFT_MASK) {
            step(&s, -1);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    ui.entry.add_controller(keys);
    if let Some(row) = ui.bar.child().and_downcast::<gtk::Box>() {
        let mut child = row.first_child();
        while let Some(w) = child {
            if let Some(button) = w.downcast_ref::<gtk::Button>() {
                let delta = if button.widget_name() == "older" {
                    1
                } else {
                    -1
                };
                let s = state.clone();
                button.connect_clicked(move |_| step(&s, delta));
            }
            child = w.next_sibling();
        }
    }
    let s = state.clone();
    search_btn.connect_clicked(move |_| open(&s));

    // Ctrl+F anywhere in the window while a chat is open.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let s = state.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        if mods.contains(gdk::ModifierType::CONTROL_MASK)
            && (key == gdk::Key::f || key == gdk::Key::F)
            && s.current_chat.borrow().is_some()
        {
            open(&s);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    state.window.add_controller(keys);
}

fn open(state: &AppState) {
    state.msg_search.bar.set_search_mode(true);
    state.msg_search.entry.grab_focus();
    run(state);
}

/// Close the bar and forget the matches (also when switching chats).
pub(super) fn close(state: &AppState) {
    let ui = &state.msg_search;
    ui.hits.borrow_mut().clear();
    ui.count.set_text("");
    if ui.bar.is_search_mode() {
        ui.entry.set_text("");
        ui.bar.set_search_mode(false);
        state.composer.view.grab_focus();
    }
}

fn run(state: &AppState) {
    let ui = &state.msg_search;
    let query = ui.entry.text().trim().to_lowercase();
    if query.is_empty() {
        ui.hits.borrow_mut().clear();
        ui.count.set_text("");
        return;
    }
    let mut hits: Vec<(i64, String)> = state
        .msg_rows
        .borrow()
        .iter()
        .filter(|(_, (_, m))| !m.unsent && m.text.to_lowercase().contains(&query))
        .map(|(id, (_, m))| (m.created_time, id.clone()))
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    *ui.hits.borrow_mut() = hits.into_iter().map(|(_, id)| id).collect();
    *ui.index.borrow_mut() = 0;
    show(state);
}

fn step(state: &AppState, delta: i32) {
    let ui = &state.msg_search;
    let n = ui.hits.borrow().len() as i32;
    if n == 0 {
        return;
    }
    let next = (*ui.index.borrow() as i32 + delta).rem_euclid(n);
    *ui.index.borrow_mut() = next as usize;
    show(state);
}

fn show(state: &AppState) {
    let ui = &state.msg_search;
    let hits = ui.hits.borrow().clone();
    if hits.is_empty() {
        ui.count.set_text(&crate::i18n::t("search_no_match"));
        return;
    }
    let index = (*ui.index.borrow()).min(hits.len() - 1);
    ui.count.set_text(&format!("{}/{}", index + 1, hits.len()));
    messages::jump_to_message(state, &hits[index]);
}
