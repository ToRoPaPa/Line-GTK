//! Multi-line message composer.
//!
//! Enter sends, Shift+Enter inserts a newline. While an input method is
//! composing (pre-edit text visible), Enter is left to the IME so picking a
//! candidate never sends a half-typed message.

use gtk::glib;
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// Lines visible before the composer starts scrolling.
const MAX_HEIGHT_PX: i32 = 120;

#[derive(Clone)]
pub struct ComposerInput {
    pub root: gtk::Overlay,
    pub view: gtk::TextView,
    placeholder: gtk::Label,
    preedit_active: Rc<Cell<bool>>,
}

impl ComposerInput {
    pub fn new() -> Self {
        let view = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .top_margin(7)
            .bottom_margin(7)
            .left_margin(2)
            .right_margin(2)
            .hexpand(true)
            .css_classes(["line-composer-text"])
            .build();
        view.set_input_hints(gtk::InputHints::SPELLCHECK | gtk::InputHints::EMOJI);

        let scroller = gtk::ScrolledWindow::builder()
            .child(&view)
            .hscrollbar_policy(gtk::PolicyType::Never)
            // A visible scrollbar reserves its own minimum height (~58px), which
            // made the empty composer two lines tall. Only show it once the
            // text is taller than MAX_HEIGHT_PX (see below).
            .vscrollbar_policy(gtk::PolicyType::External)
            .propagate_natural_height(true)
            .max_content_height(MAX_HEIGHT_PX)
            .hexpand(true)
            .build();

        let placeholder = gtk::Label::builder()
            .xalign(0.0)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Center)
            .can_target(false)
            .css_classes(["dim-label", "line-composer-placeholder"])
            .build();

        let root = gtk::Overlay::builder()
            .child(&scroller)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .css_classes(["line-composer-entry"])
            .build();
        root.add_overlay(&placeholder);

        let preedit_active = Rc::new(Cell::new(false));
        {
            let flag = preedit_active.clone();
            view.connect_preedit_changed(move |_, preedit| flag.set(!preedit.is_empty()));
        }
        {
            let ph = placeholder.clone();
            let flag = preedit_active.clone();
            let update = move |buffer: &gtk::TextBuffer| {
                ph.set_visible(buffer.char_count() == 0 && !flag.get());
            };
            let buffer = view.buffer();
            update(&buffer);
            buffer.connect_changed(update);
        }
        {
            // Hide the placeholder while the IME shows pre-edit text too.
            let ph = placeholder.clone();
            view.connect_preedit_changed(move |v, preedit| {
                ph.set_visible(v.buffer().char_count() == 0 && preedit.is_empty());
            });
        }
        {
            // Grow one line at a time (Shift+Enter or wrapping) and switch the
            // scrollbar on only when the text no longer fits.
            let sc = scroller.clone();
            let v = view.clone();
            view.buffer().connect_changed(move |_| {
                let (sc, v) = (sc.clone(), v.clone());
                glib::idle_add_local_once(move || {
                    let (_, natural, _, _) =
                        v.measure(gtk::Orientation::Vertical, v.width().max(1));
                    let policy = if natural > MAX_HEIGHT_PX {
                        gtk::PolicyType::Automatic
                    } else {
                        gtk::PolicyType::External
                    };
                    if sc.vscrollbar_policy() != policy {
                        sc.set_vscrollbar_policy(policy);
                    }
                });
            });
        }
        {
            let view2 = view.clone();
            let click = gtk::GestureClick::new();
            click.connect_pressed(move |_, _, _, _| {
                view2.grab_focus();
            });
            root.add_controller(click);
        }

        Self {
            root,
            view,
            placeholder,
            preedit_active,
        }
    }

    pub fn text(&self) -> String {
        let buffer = self.view.buffer();
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string()
    }

    pub fn set_text(&self, text: &str) {
        let buffer = self.view.buffer();
        buffer.set_text(text);
        buffer.place_cursor(&buffer.end_iter());
    }

    pub fn set_placeholder_text(&self, text: Option<&str>) {
        self.placeholder.set_label(text.unwrap_or(""));
    }

    pub fn clipboard(&self) -> gtk::gdk::Clipboard {
        self.view.clipboard()
    }

    pub fn add_controller(&self, controller: impl IsA<gtk::EventController>) {
        self.view.add_controller(controller);
    }

    /// Call `on_send` for Enter / keypad Enter (without Shift) when no IME
    /// pre-edit is in progress.
    pub fn connect_send<F: Fn() + 'static>(&self, on_send: F) {
        let keys = gtk::EventControllerKey::new();
        // Capture: run before TextView inserts the newline itself.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let preedit = self.preedit_active.clone();
        keys.connect_key_pressed(move |_, key, _, mods| {
            let is_enter = key == gtk::gdk::Key::Return || key == gtk::gdk::Key::KP_Enter;
            if !is_enter || preedit.get() {
                return glib::Propagation::Proceed;
            }
            if mods.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                return glib::Propagation::Proceed; // newline
            }
            on_send();
            glib::Propagation::Stop
        });
        self.view.add_controller(keys);
    }
}
