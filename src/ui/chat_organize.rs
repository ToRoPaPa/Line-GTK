//! Chat list organization: pinned chats on top, hiding a chat until its next
//! message, and filtering by friends / groups / official accounts.
//!
//! Based on WindyWin/Line-GTK's pinned, hidden and filtered chat lists
//! (src/ui/pinned_chats.rs, hidden_chats.rs and chat_filter.rs in
//! TangerineNightmare/line-gtk-super). Hidden chats come back with their
//! next message, like the LINE apps, so no restore screen is needed.

use super::*;

const FILTERS: [(&str, &str); 4] = [
    ("all", "chat_filter_all"),
    ("friends", "chat_filter_friends"),
    ("groups", "chat_filter_groups"),
    ("official", "chat_filter_official"),
];

pub(super) fn is_pinned(state: &AppState, mid: &str) -> bool {
    state.config.borrow().pinned_chats.iter().any(|m| m == mid)
}

fn is_hidden(state: &AppState, mid: &str) -> bool {
    state.config.borrow().hidden_chats.iter().any(|m| m == mid)
}

/// Pinned chats in the list, not counting `except`.
pub(super) fn pinned_count(state: &AppState, except: Option<&str>) -> usize {
    state
        .chats
        .borrow()
        .iter()
        .filter(|c| Some(c.mid.as_str()) != except && is_pinned(state, &c.mid))
        .count()
}

/// Stable reorder: pinned chats first, each part keeping its order.
pub(super) fn pinned_first(state: &AppState, chats: &mut [ChatInfo]) {
    chats.sort_by_key(|c| !is_pinned(state, &c.mid));
}

/// The selected categories in the saved filter ("friends,groups"); none
/// selected (or "all") means every chat.
fn selected_categories(filter: &str) -> Vec<&str> {
    filter
        .split(',')
        .map(str::trim)
        .filter(|c| matches!(*c, "friends" | "groups" | "official"))
        .collect()
}

thread_local! {
    /// The filter buttons, to show each category's unread count on them.
    static FILTER_BUTTONS: RefCell<Vec<(&'static str, gtk::ToggleButton)>> =
        const { RefCell::new(Vec::new()) };
}

/// The taskbar badge's count: unread messages in every chat, or with
/// "count only the filter" on, in the chats the filter shows. Muted chats
/// never count.
pub(super) fn badge_unread(state: &AppState) -> i64 {
    let filter = if state.config.borrow().unread_follow_filter {
        state.config.borrow().chat_filter.clone()
    } else {
        "all".into()
    };
    state
        .chats
        .borrow()
        .iter()
        .filter(|c| !c.muted && category_matches(&filter, c))
        .map(|c| c.unread.max(0))
        .sum()
}

/// Put each category's unread count on its button ("好友 2"), so a filter
/// that hides a category does not hide its new messages.
pub(super) fn refresh_filter_counts(state: &AppState) {
    let chats = state.chats.borrow();
    FILTER_BUTTONS.with(|buttons| {
        for (key, button) in buttons.borrow().iter() {
            let label_key = FILTERS
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, l)| *l)
                .unwrap_or("chat_filter_all");
            let name = crate::i18n::t(label_key);
            let n: i64 = if *key == "all" {
                0
            } else {
                chats
                    .iter()
                    .filter(|c| !c.muted && category_matches(key, c))
                    .map(|c| c.unread.max(0))
                    .sum()
            };
            button.set_label(&if n > 0 { format!("{name} {n}") } else { name });
        }
    });
}

fn category_matches(filter: &str, chat: &ChatInfo) -> bool {
    let selected = selected_categories(filter);
    selected.is_empty()
        || selected.iter().any(|c| match *c {
            "friends" => chat.kind == "dm" && chat.mid.starts_with('u'),
            "groups" => chat.kind == "group" || is_group_mid(&chat.mid),
            "official" => chat.kind == "bot",
            _ => false,
        })
}

/// Search text, category and hidden state together decide row visibility.
pub(super) fn chat_visible(state: &AppState, chat: &ChatInfo, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    let text_ok = q.is_empty()
        || chat.name.to_lowercase().contains(&q)
        || chat.preview.to_lowercase().contains(&q);
    // A search finds hidden chats too, so they stay reachable.
    let hidden_ok = !q.is_empty()
        || !is_hidden(state, &chat.mid)
        || state.current_chat.borrow().as_deref() == Some(chat.mid.as_str());
    let filter = state.config.borrow().chat_filter.clone();
    text_ok && hidden_ok && category_matches(&filter, chat)
}

pub(super) fn refilter(state: &AppState) {
    let mut query = state.search_entry.text().to_string();
    if query.is_empty() {
        query = state.compact_search_entry.text().to_string();
    }
    filter_chats(state, &query);
}

/// Mark a row as pinned (pin icon after the name).
pub(super) fn set_row_pinned(row: &gtk::ListBoxRow, pinned: bool) {
    let Some(top) = row
        .child()
        .and_then(|b| b.first_child()?.next_sibling()) // text column
        .and_then(|col| col.first_child()) // name line
        .and_downcast::<gtk::Box>()
    else {
        return;
    };
    let mut child = top.first_child();
    while let Some(w) = child {
        child = w.next_sibling();
        if w.widget_name() == "pin" {
            top.remove(&w);
        }
    }
    if pinned {
        let icon = gtk::Image::builder()
            .icon_name("view-pin-symbolic")
            .pixel_size(12)
            .css_classes(["dim-label"])
            .build();
        icon.set_widget_name("pin");
        top.append(&icon);
    }
}

/// Move a chat (and its row) to `to`.
fn move_chat(state: &AppState, mid: &str, to: usize) {
    let Some(from) = state.chats.borrow().iter().position(|c| c.mid == mid) else {
        return;
    };
    let Some(row) = state.chat_list.row_at_index(from as i32) else {
        return;
    };
    {
        let mut chats = state.chats.borrow_mut();
        let chat = chats.remove(from);
        let to = to.min(chats.len());
        chats.insert(to, chat);
    }
    state.chat_list.remove(&row);
    state.chat_list.insert(&row, to as i32);
    select_sidebar_chat(state, state.current_chat.borrow().as_deref());
}

fn toggle_pin(state: &AppState, mid: &str) {
    let pinned = !is_pinned(state, mid);
    {
        let mut cfg = state.config.borrow_mut();
        cfg.pinned_chats.retain(|m| m != mid);
        if pinned {
            cfg.pinned_chats.push(mid.to_string());
        }
        cfg.save(&state.data_dir);
    }
    let to = if pinned {
        0
    } else {
        pinned_count(state, Some(mid))
    };
    move_chat(state, mid, to);
    if let Some(pos) = state.chats.borrow().iter().position(|c| c.mid == mid)
        && let Some(row) = state.chat_list.row_at_index(pos as i32)
    {
        set_row_pinned(&row, pinned);
    }
}

fn hide_chat(state: &AppState, mid: &str) {
    {
        let mut cfg = state.config.borrow_mut();
        if !cfg.hidden_chats.iter().any(|m| m == mid) {
            cfg.hidden_chats.push(mid.to_string());
            cfg.save(&state.data_dir);
        }
    }
    refilter(state);
    toast(state, &crate::i18n::t("chat_hidden_toast"));
}

/// New activity brings a hidden chat back, like the LINE apps.
pub(super) fn unhide_on_activity(state: &AppState, mid: &str) {
    let was_hidden = {
        let mut cfg = state.config.borrow_mut();
        let before = cfg.hidden_chats.len();
        cfg.hidden_chats.retain(|m| m != mid);
        let changed = cfg.hidden_chats.len() != before;
        if changed {
            cfg.save(&state.data_dir);
        }
        changed
    };
    if was_hidden {
        refilter(state);
    }
}

/// Category buttons under the search entry, and the right-click menu.
pub(super) fn wire(state: &AppState) {
    let bar = gtk::Box::builder()
        .css_classes(["linked", "line-chat-filter"])
        .halign(gtk::Align::Center)
        .margin_top(4)
        .margin_bottom(4)
        .build();
    // Categories toggle on their own, so several can be on at once (friends
    // and groups, say). "All" is on exactly when none is, and clears them.
    let current = state.config.borrow().chat_filter.clone();
    let selected = selected_categories(&current);
    let buttons: Rc<Vec<(&'static str, gtk::ToggleButton)>> = Rc::new(
        FILTERS
            .iter()
            .map(|(key, label)| {
                let active = if *key == "all" {
                    selected.is_empty()
                } else {
                    selected.contains(key)
                };
                let button = gtk::ToggleButton::builder()
                    .label(crate::i18n::t(label))
                    .active(active)
                    .css_classes(["flat"])
                    .build();
                bar.append(&button);
                (*key, button)
            })
            .collect(),
    );
    let syncing = Rc::new(std::cell::Cell::new(false));
    for (key, button) in buttons.iter() {
        let (s, all, syncing, key) = (state.clone(), buttons.clone(), syncing.clone(), *key);
        button.connect_toggled(move |b| {
            if syncing.get() {
                return;
            }
            syncing.set(true);
            let set = |k: &str, on: bool| {
                if let Some((_, other)) = all.iter().find(|(x, _)| *x == k) {
                    other.set_active(on);
                }
            };
            if key == "all" {
                // "All" can only be turned on; doing so clears the categories.
                b.set_active(true);
                for (k, _) in all.iter().filter(|(k, _)| *k != "all") {
                    set(k, false);
                }
            }
            let mut chosen: Vec<&str> = all
                .iter()
                .filter(|(k, btn)| *k != "all" && btn.is_active())
                .map(|(k, _)| *k)
                .collect();
            // Every category on is the same as all.
            if chosen.len() == all.len() - 1 {
                for (k, _) in all.iter().filter(|(k, _)| *k != "all") {
                    set(k, false);
                }
                chosen.clear();
            }
            set("all", chosen.is_empty());
            syncing.set(false);
            {
                let mut cfg = s.config.borrow_mut();
                cfg.chat_filter = if chosen.is_empty() {
                    "all".into()
                } else {
                    chosen.join(",")
                };
                cfg.save(&s.data_dir);
            }
            refilter(&s);
            // The taskbar badge counts what the filter shows.
            refresh_tray_menu(&s);
        });
    }
    FILTER_BUTTONS.with(|b| *b.borrow_mut() = buttons.iter().cloned().collect());
    refresh_filter_counts(state);
    if let Some(sidebar) = state.search_entry.parent().and_downcast::<gtk::Box>() {
        sidebar.insert_child_after(&bar, Some(&state.search_entry));
        state
            .search_entry
            .bind_property("visible", &bar, "visible")
            .sync_create()
            .build();
    }

    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_SECONDARY)
        .build();
    let s = state.clone();
    click.connect_pressed(move |gesture, _, x, y| {
        let Some(row) = chat_row_at(&s.chat_list, x, y) else {
            return;
        };
        let Some(chat) = s.chats.borrow().get(row.index() as usize).cloned() else {
            return;
        };
        gesture.set_state(gtk::EventSequenceState::Claimed);
        show_chat_menu(&s, &chat, x, y);
    });
    state.chat_list.add_controller(click);
}

fn show_chat_menu(state: &AppState, chat: &ChatInfo, x: f64, y: f64) {
    let popover = gtk::Popover::builder().has_arrow(false).build();
    popover.set_parent(&state.chat_list);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    let items = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    let entry = |label: String| {
        let button = gtk::Button::builder()
            .label(label)
            .css_classes(["flat"])
            .build();
        if let Some(child) = button.child().and_downcast::<gtk::Label>() {
            child.set_xalign(0.0);
        }
        items.append(&button);
        button
    };
    if chat.mid.starts_with('u') {
        let profile = entry(crate::i18n::t("user_profile_view"));
        let (s, p, c) = (state.clone(), popover.clone(), chat.clone());
        profile.connect_clicked(move |_| {
            p.popdown();
            profile_card::open(&s, &c.mid, &c.name);
        });
    }
    let pin_label = if is_pinned(state, &chat.mid) {
        crate::i18n::t("chat_unpin")
    } else {
        crate::i18n::t("chat_pin")
    };
    let pin = entry(pin_label);
    let (s, p, mid) = (state.clone(), popover.clone(), chat.mid.clone());
    pin.connect_clicked(move |_| {
        p.popdown();
        toggle_pin(&s, &mid);
    });
    let hide = entry(crate::i18n::t("chat_hide"));
    let (s, p, mid) = (state.clone(), popover.clone(), chat.mid.clone());
    hide.connect_clicked(move |_| {
        p.popdown();
        hide_chat(&s, &mid);
    });
    popover.set_child(Some(&items));
    popover.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    popover.popup();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(mid: &str, kind: &str) -> ChatInfo {
        ChatInfo {
            mid: mid.into(),
            name: String::new(),
            kind: kind.into(),
            avatar_path: None,
            last_activity: 0,
            unread: 0,
            preview: String::new(),
            muted: false,
        }
    }

    #[test]
    fn categories_combine() {
        let friend = chat("u1", "dm");
        let group = chat("c1", "group");
        let bot = chat("u2", "bot");
        assert!(category_matches("all", &bot));
        assert!(category_matches("", &bot));
        assert!(category_matches("friends,groups", &friend));
        assert!(category_matches("friends,groups", &group));
        assert!(!category_matches("friends,groups", &bot));
        assert!(category_matches("groups", &group));
        assert!(!category_matches("groups", &friend));
    }
}
