//! Group @mentions: the member picker in the composer, the ranges sent with
//! a message, and highlighting received ones.
//!
//! Based on WindyWin/Line-GTK's mention support (src/ui/mentions.rs in
//! TangerineNightmare/line-gtk-super), reduced to the picker and send path.

use super::*;
use crate::protocol::Mention;

/// Picker rows shown at once.
const MAX_ROWS: usize = 8;

#[derive(Clone, Debug)]
pub(super) struct MentionPick {
    name: String,
    mid: String,
    all: bool,
}

pub(super) struct MentionUi {
    popover: gtk::Popover,
    list: gtk::ListBox,
    /// Group mid -> members (mid, name), from the sidecar.
    members: RefCell<HashMap<String, Vec<(String, String)>>>,
    requested: RefCell<HashSet<String>>,
    /// Mentions picked in the current draft, in text order.
    picked: RefCell<Vec<MentionPick>>,
    /// Char offsets of the "@query" being completed.
    range: RefCell<Option<(i32, i32)>>,
    shown: RefCell<Vec<MentionPick>>,
}

impl MentionUi {
    pub(super) fn new(anchor: &impl IsA<gtk::Widget>) -> Self {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .activate_on_single_click(true)
            .can_focus(false)
            .css_classes(["navigation-sidebar"])
            .build();
        let popover = gtk::Popover::builder()
            .has_arrow(false)
            .autohide(false)
            .can_focus(false)
            .position(gtk::PositionType::Top)
            .halign(gtk::Align::Start)
            .child(&list)
            .build();
        popover.set_parent(anchor);
        Self {
            popover,
            list,
            members: RefCell::new(HashMap::new()),
            requested: RefCell::new(HashSet::new()),
            picked: RefCell::new(Vec::new()),
            range: RefCell::new(None),
            shown: RefCell::new(Vec::new()),
        }
    }
}

pub(super) fn wire(state: &AppState) {
    let s = state.clone();
    state
        .composer
        .view
        .buffer()
        .connect_changed(move |_| update(&s));

    let s = state.clone();
    state.mention_ui.list.connect_row_activated(move |_, row| {
        s.mention_ui.list.select_row(Some(row));
        accept_selected(&s);
    });

    // Up/Down/Tab/Esc while the picker is open; Enter goes through
    // send_current, which accepts the selection instead of sending.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let s = state.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if !is_open(&s) {
            return glib::Propagation::Proceed;
        }
        let ui = &s.mention_ui;
        let n = ui.shown.borrow().len() as i32;
        let current = ui.list.selected_row().map(|r| r.index()).unwrap_or(0);
        match key {
            gdk::Key::Down => select(&s, (current + 1).rem_euclid(n.max(1))),
            gdk::Key::Up => select(&s, (current - 1).rem_euclid(n.max(1))),
            gdk::Key::Tab => accept_selected(&s),
            gdk::Key::Escape => hide(&s),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    state.composer.add_controller(keys);
}

pub(super) fn is_open(state: &AppState) -> bool {
    state.mention_ui.popover.is_visible()
}

fn hide(state: &AppState) {
    *state.mention_ui.range.borrow_mut() = None;
    if state.mention_ui.popover.is_visible() {
        state.mention_ui.popover.popdown();
    }
}

/// Close the picker, keeping the picks (Esc).
pub(super) fn reset_popup(state: &AppState) {
    hide(state);
}

/// Forget picks and close the picker (chat switched).
pub(super) fn reset(state: &AppState) {
    state.mention_ui.picked.borrow_mut().clear();
    hide(state);
}

fn select(state: &AppState, index: i32) {
    if let Some(row) = state.mention_ui.list.row_at_index(index) {
        state.mention_ui.list.select_row(Some(&row));
    }
}

/// The "@query" right before the cursor: '@' at the start or after a space,
/// and no space in the query.
fn current_query(state: &AppState) -> Option<(i32, i32, String)> {
    let buffer = state.composer.view.buffer();
    let cursor = buffer.iter_at_mark(&buffer.get_insert()).offset();
    let before: Vec<char> = buffer
        .text(&buffer.start_iter(), &buffer.iter_at_offset(cursor), false)
        .chars()
        .collect();
    let at = before.iter().rposition(|c| *c == '@')?;
    let query: String = before[at + 1..].iter().collect();
    if query.chars().any(char::is_whitespace) || query.chars().count() > 30 {
        return None;
    }
    if at > 0 && !before[at - 1].is_whitespace() {
        return None;
    }
    Some((at as i32, cursor, query))
}

fn update(state: &AppState) {
    let chat = state.current_chat.borrow().clone().unwrap_or_default();
    if !chat.starts_with('c') {
        hide(state);
        return;
    }
    let Some((start, end, query)) = current_query(state) else {
        hide(state);
        return;
    };
    let ui = &state.mention_ui;
    let Some(members) = ui.members.borrow().get(&chat).cloned() else {
        if ui.requested.borrow_mut().insert(chat.clone())
            && let Ok(id) = state.sidecar.mention_members(&chat)
        {
            state
                .pending
                .borrow_mut()
                .insert(id, Pending::MentionMembers { chat_mid: chat });
        }
        return;
    };
    let q = query.to_lowercase();
    let all_label = crate::i18n::t("mention_all");
    let mut shown = Vec::new();
    if all_label.to_lowercase().contains(&q) || "all".starts_with(&q) {
        shown.push(MentionPick {
            name: all_label,
            mid: String::new(),
            all: true,
        });
    }
    shown.extend(
        members
            .iter()
            .filter(|(_, name)| name.to_lowercase().contains(&q))
            .take(MAX_ROWS)
            .map(|(mid, name)| MentionPick {
                name: name.clone(),
                mid: mid.clone(),
                all: false,
            }),
    );
    shown.truncate(MAX_ROWS);
    if shown.is_empty() {
        hide(state);
        return;
    }
    ui.list.remove_all();
    for pick in &shown {
        let label = gtk::Label::builder()
            .label(format!("@{}", pick.name))
            .xalign(0.0)
            .margin_start(6)
            .margin_end(6)
            .margin_top(2)
            .margin_bottom(2)
            .build();
        ui.list.append(&label);
    }
    *ui.shown.borrow_mut() = shown;
    *ui.range.borrow_mut() = Some((start, end));
    select(state, 0);
    if !ui.popover.is_visible() {
        ui.popover.popup();
    }
}

/// Replace "@query" with "@Name " and remember the pick.
pub(super) fn accept_selected(state: &AppState) {
    let ui = &state.mention_ui;
    let index = ui.list.selected_row().map(|r| r.index()).unwrap_or(0);
    let pick = ui.shown.borrow().get(index.max(0) as usize).cloned();
    let range = *ui.range.borrow();
    hide(state);
    let (Some(pick), Some((start, end))) = (pick, range) else {
        return;
    };
    let buffer = state.composer.view.buffer();
    let mut a = buffer.iter_at_offset(start);
    let mut b = buffer.iter_at_offset(end);
    buffer.delete(&mut a, &mut b);
    let mut at = buffer.iter_at_offset(start);
    buffer.insert(&mut at, &format!("@{} ", pick.name));
    ui.picked.borrow_mut().push(pick);
    hide(state);
}

/// Ranges (in chars) of the picked mentions still present in `text`, in
/// order; clears the picks for the next draft.
pub(super) fn take_mentions(state: &AppState, text: &str) -> Vec<Mention> {
    let picks = std::mem::take(&mut *state.mention_ui.picked.borrow_mut());
    let chars: Vec<char> = text.chars().collect();
    let mut from = 0;
    let mut out = Vec::new();
    for pick in picks {
        let needle: Vec<char> = format!("@{}", pick.name).chars().collect();
        let Some(pos) = (from..chars.len().saturating_sub(needle.len() - 1))
            .find(|&i| chars[i..i + needle.len()] == needle[..])
        else {
            continue;
        };
        out.push(Mention {
            start: pos,
            end: pos + needle.len(),
            mid: pick.mid,
            all: pick.all,
        });
        from = pos + needle.len();
    }
    out
}

/// A member lookup failed: allow another try the next time "@" is typed.
pub(super) fn forget_request(state: &AppState, chat_mid: &str) {
    state.mention_ui.requested.borrow_mut().remove(chat_mid);
}

pub(super) fn apply_members(state: &AppState, chat_mid: &str, result: &serde_json::Value) {
    let members: Vec<(String, String)> = result
        .get("members")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|m| {
                    let mid = m.get("mid")?.as_str()?.to_string();
                    let name = m.get("name")?.as_str()?.to_string();
                    Some((mid, name))
                })
                .collect()
        })
        .unwrap_or_default();
    state
        .mention_ui
        .members
        .borrow_mut()
        .insert(chat_mid.to_string(), members);
    if state.current_chat.borrow().as_deref() == Some(chat_mid) {
        update(state);
    }
}

/// Pango markup for a message with mentions: the mentioned names in bold
/// LINE green.
pub(super) fn mention_markup(text: &str, mentions: &[Mention]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    for m in mentions {
        if m.start < at || m.end > chars.len() || m.start >= m.end {
            continue;
        }
        let plain: String = chars[at..m.start].iter().collect();
        let name: String = chars[m.start..m.end].iter().collect();
        out.push_str(&glib::markup_escape_text(&plain));
        out.push_str("<span weight=\"bold\" foreground=\"#06c755\">");
        out.push_str(&glib::markup_escape_text(&name));
        out.push_str("</span>");
        at = m.end;
    }
    let rest: String = chars[at..].iter().collect();
    out.push_str(&glib::markup_escape_text(&rest));
    out
}

/// The message mentions us (by name or @All).
pub(super) fn mentions_me(state: &AppState, msg: &MessageInfo) -> bool {
    let me = state.self_mid.borrow().clone().unwrap_or_default();
    msg.mentions
        .iter()
        .any(|m| m.all || (!me.is_empty() && m.mid == me))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_highlights_ranges_and_escapes() {
        let mentions = vec![Mention {
            start: 0,
            end: 3,
            mid: "u1".into(),
            all: false,
        }];
        assert_eq!(
            mention_markup("@小明 <b>", &mentions),
            "<span weight=\"bold\" foreground=\"#06c755\">@小明</span> &lt;b&gt;"
        );
    }
}
