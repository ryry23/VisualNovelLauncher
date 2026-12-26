use super::theme;
use gpui::{
    App, Bounds, ClipboardItem, Context, ElementId, ElementInputHandler, EntityInputHandler,
    FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Point,
    Render, SharedString, UTF16Selection, Window, div, prelude::*, px,
};
use std::ops::Range;

pub struct TextInput {
    id: ElementId,
    focus_handle: FocusHandle,
    value: String,
    placeholder: SharedString,
    cursor: usize,
    marked_range: Option<Range<usize>>,
    numeric_only: bool,
    disabled: bool,
    last_bounds: Option<Bounds<Pixels>>,
}

impl TextInput {
    pub fn new(
        id: impl Into<ElementId>,
        placeholder: impl Into<SharedString>,
        numeric_only: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            focus_handle: cx.focus_handle(),
            value: String::new(),
            placeholder: placeholder.into(),
            cursor: 0,
            marked_range: None,
            numeric_only,
            disabled: false,
            last_bounds: None,
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        self.cursor = self.value.len();
        self.marked_range = None;
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            cx.notify();
        }
    }

    fn filter_text(&self, text: &str) -> String {
        if self.numeric_only {
            text.chars().filter(char::is_ascii_digit).collect()
        } else {
            text.chars().filter(|&c| c != '\r' && c != '\n').collect()
        }
    }

    fn clamp_cursor(&mut self) {
        self.cursor = self.cursor.min(self.value.len());
        while self.cursor > 0 && !self.value.is_char_boundary(self.cursor) {
            self.cursor -= 1;
        }
    }

    fn prev_char_boundary(&self, idx: usize) -> usize {
        if idx == 0 {
            return 0;
        }
        let mut prev = idx - 1;
        while prev > 0 && !self.value.is_char_boundary(prev) {
            prev -= 1;
        }
        prev
    }

    fn next_char_boundary(&self, idx: usize) -> usize {
        if idx >= self.value.len() {
            return self.value.len();
        }
        let mut next = idx + 1;
        while next < self.value.len() && !self.value.is_char_boundary(next) {
            next += 1;
        }
        next
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;
        for ch in self.value.chars() {
            if utf16 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf8
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;
        for ch in self.value.chars() {
            if utf8 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf16
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;

        if mods.control && !mods.alt {
            match key {
                "v" => {
                    if let Some(item) = cx.read_from_clipboard()
                        && let Some(text) = item.text()
                    {
                        let filtered = self.filter_text(&text);
                        if !filtered.is_empty() {
                            self.clamp_cursor();
                            self.value.insert_str(self.cursor, &filtered);
                            self.cursor += filtered.len();
                            self.marked_range = None;
                            cx.notify();
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                "c" => {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                    cx.stop_propagation();
                    return;
                }
                "x" => {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                    self.value.clear();
                    self.cursor = 0;
                    self.marked_range = None;
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "a" => {
                    self.cursor = self.value.len();
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }

        match key {
            "backspace" => {
                self.clamp_cursor();
                if self.cursor > 0 {
                    let prev = self.prev_char_boundary(self.cursor);
                    self.value.replace_range(prev..self.cursor, "");
                    self.cursor = prev;
                    self.marked_range = None;
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "delete" => {
                self.clamp_cursor();
                if self.cursor < self.value.len() {
                    let next = self.next_char_boundary(self.cursor);
                    self.value.replace_range(self.cursor..next, "");
                    self.marked_range = None;
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" => {
                self.cursor = self.prev_char_boundary(self.cursor);
                cx.notify();
                cx.stop_propagation();
            }
            "right" => {
                self.cursor = self.next_char_boundary(self.cursor);
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                self.cursor = 0;
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                self.cursor = self.value.len();
                cx.notify();
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.value[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let pos = self.offset_to_utf16(self.cursor);
        Some(UTF16Selection {
            range: pos..pos,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let filtered = self.filter_text(new_text);
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked_range.clone())
            .unwrap_or(self.cursor..self.cursor);
        self.value.replace_range(range.clone(), &filtered);
        self.cursor = range.start + filtered.len();
        self.marked_range = None;
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let filtered = self.filter_text(new_text);
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked_range.clone())
            .unwrap_or(self.cursor..self.cursor);
        self.value.replace_range(range.clone(), &filtered);
        if filtered.is_empty() {
            self.marked_range = None;
            self.cursor = range.start;
        } else {
            self.marked_range = Some(range.start..range.start + filtered.len());
            self.cursor = new_selected_range_utf16
                .map(|r| range.start + self.offset_from_utf16(r.end).min(filtered.len()))
                .unwrap_or(range.start + filtered.len());
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(self.last_bounds.unwrap_or(bounds))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.offset_to_utf16(self.cursor))
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window) && !self.disabled;
        let entity = cx.entity().clone();
        if focused {
            window.handle_input(
                &self.focus_handle,
                ElementInputHandler::new(self.last_bounds.unwrap_or_default(), entity),
                cx,
            );
        }

        let border = if focused {
            theme::BORDER_FOCUS
        } else {
            theme::BORDER_SUBTLE
        };
        let bg = if self.disabled {
            theme::BG_SURFACE
        } else {
            theme::BG_INPUT
        };
        let text_color = if self.disabled {
            theme::TEXT_MUTED
        } else {
            theme::TEXT_PRIMARY
        };

        let is_empty = self.value.is_empty();
        let display_content = if is_empty && !focused {
            div()
                .text_color(theme::color(theme::TEXT_MUTED))
                .truncate()
                .child(self.placeholder.clone())
                .into_any_element()
        } else if focused {
            self.clamp_cursor();
            let before = self.value[..self.cursor].to_string();
            let after = self.value[self.cursor..].to_string();
            div()
                .flex()
                .items_center()
                .overflow_hidden()
                .text_color(theme::color(text_color))
                .child(before)
                .child(div().w(px(1.5)).h(px(15.0)).bg(theme::color(theme::ACCENT)))
                .child(after)
                .into_any_element()
        } else {
            div()
                .text_color(theme::color(text_color))
                .truncate()
                .child(self.value.clone())
                .into_any_element()
        };

        div()
            .id(self.id.clone())
            .track_focus(&self.focus_handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    if !this.disabled {
                        this.focus_handle.focus(window, cx);
                        this.cursor = this.value.len();
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(Self::handle_key_down))
            .h(px(32.0))
            .px(px(10.0))
            .rounded(px(theme::RADIUS_SM))
            .bg(theme::color(bg))
            .border_1()
            .border_color(theme::color(border))
            .flex()
            .items_center()
            .text_size(px(13.0))
            .overflow_hidden()
            .when(!self.disabled, |s| s.cursor_text())
            .child(display_content)
    }
}
