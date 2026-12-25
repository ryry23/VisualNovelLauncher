use super::text_input::TextInput;
use super::theme;
use crate::model::{AppProfile, ProfileStore};
use crate::win32::display::DisplayMode;
use crate::win32::dpi::{DpiOverrideGuard, current_dpi_percent};
use crate::win32::icon::extract_icon_image;
use crate::win32::launch::{LaunchInfo, launch_shell_execute};
use crate::win32::process;
use gpui::{
    AnyElement, Context, Entity, ExternalPaths, FocusHandle, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, Render, RenderImage, SharedString, Window, div, img, prelude::*,
    px,
};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    WideCard,
    SquareCard,
    SlimList,
}

enum ModalState {
    None,
    Edit(Box<ProfileEditor>),
    ConfirmDelete(usize),
}

struct ProfileEditor {
    editing_index: Option<usize>,
    name: Entity<TextInput>,
    path: Entity<TextInput>,
    arguments: Entity<TextInput>,
    change_resolution: bool,
    width: Entity<TextInput>,
    height: Entity<TextInput>,
    change_refresh_rate: bool,
    refresh_rate: Entity<TextInput>,
    ignore_dpi_scaling: bool,
    restore_delay_ms: Entity<TextInput>,
    icon_preview: Option<Arc<RenderImage>>,
    last_preview_path: String,
    error_message: Option<String>,
}

enum LaunchEvent {
    Status(String),
    Finished {
        error: Option<String>,
        restore_error: Option<String>,
    },
}

pub struct LauncherApp {
    focus_handle: FocusHandle,
    store: ProfileStore,
    profiles: Vec<AppProfile>,
    icons: Vec<Option<Arc<RenderImage>>>,
    selected: Option<usize>,
    view_mode: ViewMode,
    running: bool,
    status: String,
    banner: Option<(String, bool)>,
    dpi_percent: u32,
    display_summary: String,
    modal: ModalState,
    drop_queue: VecDeque<PathBuf>,
}

impl LauncherApp {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = ProfileStore::default_portable();
        let (profiles, banner) = match store.load() {
            Ok(list) => (list, None),
            Err(err) => (Vec::new(), Some((err, true))),
        };
        let icons = load_icons_for_profiles(&profiles);
        let selected = (!profiles.is_empty()).then_some(0);
        let dpi_percent = current_dpi_percent();
        let display_summary = DisplayMode::current()
            .map(|m| m.summary())
            .unwrap_or_else(|_| "表示モード取得不可".to_string());

        Self {
            focus_handle: cx.focus_handle(),
            store,
            profiles,
            icons,
            selected,
            view_mode: ViewMode::WideCard,
            running: false,
            status: "アプリを選択してください".to_string(),
            banner,
            dpi_percent,
            display_summary,
            modal: ModalState::None,
            drop_queue: VecDeque::new(),
        }
    }

    pub fn allow_window_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.running {
            self.banner = Some((
                "起動したアプリを終了してから閉じてください。".to_string(),
                false,
            ));
            cx.notify();
            false
        } else {
            true
        }
    }

    fn save_profiles(&mut self) {
        if let Err(err) = self.store.save(&self.profiles) {
            self.banner = Some((err, true));
        }
    }

    fn reload_icons(&mut self) {
        self.icons = load_icons_for_profiles(&self.profiles);
    }

    fn open_editor(
        &mut self,
        editing_index: Option<usize>,
        initial: AppProfile,
        cx: &mut Context<Self>,
    ) {
        let name = cx.new(|cx| {
            let mut input = TextInput::new("edit-name", "アプリの表示名", false, cx);
            input.set_value(initial.name.clone(), cx);
            input
        });
        let path = cx.new(|cx| {
            let mut input = TextInput::new("edit-path", r"C:\Games\...\Game.exe", false, cx);
            input.set_value(initial.path.clone(), cx);
            input
        });
        let arguments = cx.new(|cx| {
            let mut input = TextInput::new("edit-args", "任意（例: -fullscreen）", false, cx);
            input.set_value(initial.arguments.clone(), cx);
            input
        });
        let width = cx.new(|cx| {
            let mut input = TextInput::new("edit-width", "800", true, cx);
            input.set_value(initial.width.to_string(), cx);
            input.set_disabled(!initial.change_resolution, cx);
            input
        });
        let height = cx.new(|cx| {
            let mut input = TextInput::new("edit-height", "600", true, cx);
            input.set_value(initial.height.to_string(), cx);
            input.set_disabled(!initial.change_resolution, cx);
            input
        });
        let refresh_rate = cx.new(|cx| {
            let mut input = TextInput::new("edit-hz", "60", true, cx);
            input.set_value(initial.refresh_rate.to_string(), cx);
            input.set_disabled(!initial.change_refresh_rate, cx);
            input
        });
        let restore_delay_ms = cx.new(|cx| {
            let mut input = TextInput::new("edit-delay", "500", true, cx);
            input.set_value(initial.restore_delay_ms.to_string(), cx);
            input
        });

        let icon_preview = if !initial.path.is_empty() && Path::new(&initial.path).exists() {
            let info = LaunchInfo::resolve(&initial.path, &initial.arguments);
            extract_icon_image(&info.icon_path)
        } else {
            None
        };

        self.modal = ModalState::Edit(Box::new(ProfileEditor {
            editing_index,
            name,
            path,
            arguments,
            change_resolution: initial.change_resolution,
            width,
            height,
            change_refresh_rate: initial.change_refresh_rate,
            refresh_rate,
            ignore_dpi_scaling: initial.ignore_dpi_scaling,
            restore_delay_ms,
            icon_preview,
            last_preview_path: initial.path,
            error_message: None,
        }));
        cx.notify();
    }

    fn open_next_dropped(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.drop_queue.pop_front() {
            let path_str = path.to_string_lossy().into_owned();
            let info = LaunchInfo::resolve(&path_str, "");
            let initial = AppProfile {
                name: info.default_display_name(),
                path: path_str,
                change_resolution: false,
                change_refresh_rate: false,
                ..AppProfile::default()
            };
            self.open_editor(None, initial, cx);
        }
    }

    fn handle_file_drop(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let valid: Vec<PathBuf> = paths
            .paths()
            .iter()
            .filter(|p| {
                p.is_file()
                    && p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("lnk")
                    })
            })
            .cloned()
            .collect();
        if valid.is_empty() {
            return;
        }
        self.drop_queue.extend(valid);
        if matches!(self.modal, ModalState::None) {
            self.open_next_dropped(cx);
        }
    }

    fn sync_editor_preview(&mut self, cx: &mut Context<Self>) {
        let ModalState::Edit(editor) = &mut self.modal else {
            return;
        };
        let current_path = editor.path.read(cx).value().trim().to_string();
        if current_path == editor.last_preview_path {
            return;
        }
        editor.last_preview_path = current_path.clone();
        if current_path.is_empty() || !Path::new(&current_path).exists() {
            editor.icon_preview = None;
            return;
        }
        let args = editor.arguments.read(cx).value().to_string();
        let info = LaunchInfo::resolve(&current_path, &args);
        editor.icon_preview = extract_icon_image(&info.icon_path);
        if editor.name.read(cx).value().trim().is_empty() {
            let default_name = info.default_display_name();
            if !default_name.is_empty() {
                editor
                    .name
                    .update(cx, |input, cx| input.set_value(default_name, cx));
            }
        }
    }

    fn browse_executable(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .add_filter("Applications and shortcuts (*.exe;*.lnk)", &["exe", "lnk"])
            .add_filter("All files (*.*)", &["*"])
            .pick_file();
        let Some(file) = picked else {
            return;
        };
        let path_str = file.to_string_lossy().into_owned();
        if let ModalState::Edit(editor) = &mut self.modal {
            editor
                .path
                .update(cx, |input, cx| input.set_value(path_str.clone(), cx));
            if editor.name.read(cx).value().trim().is_empty() {
                let default_name = LaunchInfo::resolve(&path_str, "").default_display_name();
                editor
                    .name
                    .update(cx, |input, cx| input.set_value(default_name, cx));
            }
            editor.last_preview_path.clear();
        }
        self.sync_editor_preview(cx);
        cx.notify();
    }

    fn save_editor(&mut self, cx: &mut Context<Self>) {
        let ModalState::Edit(editor) = &mut self.modal else {
            return;
        };
        let name = editor.name.read(cx).value().trim().to_string();
        let path = editor.path.read(cx).value().trim().to_string();
        if name.is_empty() || !Path::new(&path).is_file() {
            editor.error_message =
                Some("名前と有効な EXE / ショートカットを指定してください。".to_string());
            cx.notify();
            return;
        }

        let width = parse_clamped_i32(editor.width.read(cx).value(), 800, 320, 16384);
        let height = parse_clamped_i32(editor.height.read(cx).value(), 600, 200, 16384);
        let refresh_rate = parse_clamped_i32(editor.refresh_rate.read(cx).value(), 60, 23, 1000);
        let restore_delay_ms =
            parse_clamped_i32(editor.restore_delay_ms.read(cx).value(), 500, 0, 10000);

        let profile = AppProfile {
            name,
            path,
            arguments: editor.arguments.read(cx).value().to_string(),
            change_resolution: editor.change_resolution,
            change_refresh_rate: editor.change_refresh_rate,
            ignore_dpi_scaling: editor.ignore_dpi_scaling,
            width,
            height,
            refresh_rate,
            restore_delay_ms,
        };
        let editing_index = editor.editing_index;

        match editing_index {
            Some(idx) if idx < self.profiles.len() => {
                self.profiles[idx] = profile;
                self.selected = Some(idx);
            }
            _ => {
                self.profiles.push(profile);
                self.selected = Some(self.profiles.len() - 1);
            }
        }
        self.modal = ModalState::None;
        self.save_profiles();
        self.reload_icons();
        self.open_next_dropped(cx);
        cx.notify();
    }

    fn cancel_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = ModalState::None;
        self.open_next_dropped(cx);
        cx.notify();
    }

    fn move_selected(&mut self, offset: isize, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let Some(index) = self.selected else {
            return;
        };
        let dest = index as isize + offset;
        if dest < 0 || dest >= self.profiles.len() as isize {
            return;
        }
        let dest = dest as usize;
        self.profiles.swap(index, dest);
        self.icons.swap(index, dest);
        self.selected = Some(dest);
        self.save_profiles();
        cx.notify();
    }

    fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        if let ModalState::ConfirmDelete(idx) = self.modal
            && idx < self.profiles.len()
        {
            self.profiles.remove(idx);
            if idx < self.icons.len() {
                self.icons.remove(idx);
            }
            self.selected = if self.profiles.is_empty() {
                None
            } else {
                Some(idx.min(self.profiles.len() - 1))
            };
            self.save_profiles();
        }
        self.modal = ModalState::None;
        cx.notify();
    }

    fn launch_selected(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let Some(profile) = self.selected.and_then(|i| self.profiles.get(i)).cloned() else {
            return;
        };
        if !Path::new(&profile.path).is_file() {
            self.banner = Some((
                "アプリが見つかりません。設定を編集してください。".to_string(),
                true,
            ));
            cx.notify();
            return;
        }

        self.running = true;
        self.banner = None;
        self.status = "起動を準備しています…".to_string();
        cx.notify();

        let (tx, rx) = std::sync::mpsc::channel::<LaunchEvent>();
        std::thread::spawn(move || run_launch_sequence(profile, &tx));

        cx.spawn(async move |this, cx| {
            loop {
                match rx.try_recv() {
                    Ok(LaunchEvent::Status(msg)) => {
                        let _ = this.update(cx, |app, cx| {
                            app.status = msg;
                            cx.notify();
                        });
                    }
                    Ok(LaunchEvent::Finished {
                        error,
                        restore_error,
                    }) => {
                        let _ = this.update(cx, |app, cx| {
                            app.running = false;
                            app.status = "アプリを選択してください".to_string();
                            app.display_summary = DisplayMode::current()
                                .map(|m| m.summary())
                                .unwrap_or_else(|_| app.display_summary.clone());
                            if let Some(err) = error.or(restore_error) {
                                app.banner = Some((err, true));
                            }
                            cx.notify();
                        });
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(80))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        let _ = this.update(cx, |app, cx| {
                            app.running = false;
                            app.status = "アプリを選択してください".to_string();
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn render_view_mode_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.view_mode;
        div()
            .p(px(2.0))
            .rounded(px(theme::RADIUS_SM))
            .bg(theme::color(theme::BG_INPUT))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(
                view_mode_button(
                    "view-mode-wide",
                    mode == ViewMode::WideCard,
                    icon_wide_cards(mode == ViewMode::WideCard),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.view_mode = ViewMode::WideCard;
                    cx.notify();
                })),
            )
            .child(
                view_mode_button(
                    "view-mode-square",
                    mode == ViewMode::SquareCard,
                    icon_square_cards(mode == ViewMode::SquareCard),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.view_mode = ViewMode::SquareCard;
                    cx.notify();
                })),
            )
            .child(
                view_mode_button(
                    "view-mode-list",
                    mode == ViewMode::SlimList,
                    icon_slim_list(mode == ViewMode::SlimList),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.view_mode = ViewMode::SlimList;
                    cx.notify();
                })),
            )
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected;
        let can_edit = selected.is_some() && !self.running;
        let can_up = selected.is_some_and(|i| i > 0) && !self.running;
        let can_down = selected.is_some_and(|i| i + 1 < self.profiles.len()) && !self.running;
        let move_prev_label = match self.view_mode {
            ViewMode::SlimList => "↑",
            ViewMode::WideCard | ViewMode::SquareCard => "←",
        };
        let move_next_label = match self.view_mode {
            ViewMode::SlimList => "↓",
            ViewMode::WideCard | ViewMode::SquareCard => "→",
        };

        div()
            .px(px(16.0))
            .py(px(12.0))
            .bg(theme::color(theme::BG_SURFACE))
            .border_b_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .child("登録済みタイトル"),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(99.0))
                            .bg(theme::color(theme::BG_BADGE))
                            .text_size(px(11.0))
                            .text_color(theme::color(theme::TEXT_SECONDARY))
                            .child(format!("{}", self.profiles.len())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(self.render_view_mode_switcher(cx))
                    .child(
                        div()
                            .w(px(1.0))
                            .h(px(18.0))
                            .mx(px(2.0))
                            .bg(theme::color(theme::BORDER_SUBTLE)),
                    )
                    .child(
                        tool_button("btn-up", move_prev_label, can_up, false)
                            .on_click(cx.listener(|this, _, _, cx| this.move_selected(-1, cx))),
                    )
                    .child(
                        tool_button("btn-down", move_next_label, can_down, false)
                            .on_click(cx.listener(|this, _, _, cx| this.move_selected(1, cx))),
                    )
                    .child(
                        tool_button("btn-edit", "編集", can_edit, false).on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(idx) = this.selected
                                    && let Some(p) = this.profiles.get(idx).cloned()
                                {
                                    this.open_editor(Some(idx), p, cx);
                                }
                            },
                        )),
                    )
                    .child(
                        tool_button("btn-remove", "−", can_edit, true).on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(idx) = this.selected
                                    && !this.running
                                {
                                    this.modal = ModalState::ConfirmDelete(idx);
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .child(
                        div()
                            .id("btn-add")
                            .h(px(30.0))
                            .px(px(12.0))
                            .rounded(px(theme::RADIUS_SM))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .bg(theme::color(if self.running {
                                theme::BG_BADGE
                            } else {
                                theme::ACCENT
                            }))
                            .text_color(theme::color(if self.running {
                                theme::TEXT_MUTED
                            } else {
                                theme::TEXT_ON_ACCENT
                            }))
                            .when(!self.running, |s| {
                                s.cursor_pointer()
                                    .hover(|h| h.bg(theme::color(theme::ACCENT_HOVER)))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.running {
                                    this.open_editor(
                                        None,
                                        AppProfile {
                                            change_refresh_rate: false,
                                            ..AppProfile::default()
                                        },
                                        cx,
                                    );
                                }
                            }))
                            .child("+ 追加"),
                    ),
            )
    }

    fn render_list(&self, viewport_width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div()
            .id("profile-list")
            .flex_1()
            .overflow_y_scroll()
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0));

        if self.profiles.is_empty() {
            list = list.child(
                div()
                    .flex_1()
                    .min_h(px(240.0))
                    .rounded(px(theme::RADIUS_LG))
                    .border_1()
                    .border_color(theme::color(theme::BORDER_SUBTLE))
                    .bg(theme::color(theme::BG_SURFACE))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .child("登録されているアプリがありません"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme::color(theme::TEXT_MUTED))
                            .child("右上の「+ 追加」または .exe / .lnk をドラッグ＆ドロップしてください"),
                    ),
            );
            return list;
        }

        match self.view_mode {
            ViewMode::SlimList => {
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let is_selected = self.selected == Some(idx);
                    let icon = self.icons.get(idx).and_then(Clone::clone);
                    list = list.child(self.render_profile_row(idx, profile, icon, is_selected, cx));
                }
            }
            ViewMode::WideCard => {
                let cols = if viewport_width >= 960.0 {
                    3
                } else if viewport_width >= 560.0 {
                    2
                } else {
                    1
                };
                for chunk_start in (0..self.profiles.len()).step_by(cols) {
                    let mut row = div().flex().flex_row().gap(px(10.0));
                    for offset in 0..cols {
                        let idx = chunk_start + offset;
                        if let Some(profile) = self.profiles.get(idx) {
                            let is_selected = self.selected == Some(idx);
                            let icon = self.icons.get(idx).and_then(Clone::clone);
                            row = row.child(self.render_wide_card(
                                idx,
                                profile,
                                icon,
                                is_selected,
                                cx,
                            ));
                        } else {
                            row = row.child(div().flex_1());
                        }
                    }
                    list = list.child(row);
                }
            }
            ViewMode::SquareCard => {
                let cols = ((viewport_width - 28.0) / 160.0).floor().clamp(3.0, 5.0) as usize;
                for chunk_start in (0..self.profiles.len()).step_by(cols) {
                    let mut row = div().flex().flex_row().gap(px(10.0));
                    for offset in 0..cols {
                        let idx = chunk_start + offset;
                        if let Some(profile) = self.profiles.get(idx) {
                            let is_selected = self.selected == Some(idx);
                            let icon = self.icons.get(idx).and_then(Clone::clone);
                            row = row.child(self.render_square_card(
                                idx,
                                profile,
                                icon,
                                is_selected,
                                cx,
                            ));
                        } else {
                            row = row.child(div().flex_1());
                        }
                    }
                    list = list.child(row);
                }
            }
        }

        list.child(
            div()
                .mt(px(4.0))
                .py(px(10.0))
                .rounded(px(theme::RADIUS_MD))
                .border_1()
                .border_color(theme::color(theme::BORDER_SUBTLE))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(theme::color(theme::TEXT_MUTED))
                .child(".exe / .lnk をウィンドウへドラッグ＆ドロップして追加"),
        )
    }

    fn render_wide_card(
        &self,
        idx: usize,
        profile: &AppProfile,
        icon: Option<Arc<RenderImage>>,
        is_selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let badges = build_profile_badges(profile, self.dpi_percent);

        let icon_box = div()
            .w(px(44.0))
            .h(px(44.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(theme::color(theme::BG_BADGE))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .overflow_hidden()
            .child(match icon {
                Some(render_img) => img(render_img).w(px(32.0)).h(px(32.0)).into_any_element(),
                None => div()
                    .text_size(px(16.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::color(theme::ACCENT))
                    .child(initial_char)
                    .into_any_element(),
            });

        let mut badge_wrap = div().flex().flex_wrap().gap(px(5.0));
        for (label, highlight) in badges {
            badge_wrap = badge_wrap.child(badge_pill(label, highlight));
        }

        div()
            .id(("wide-card", idx))
            .flex_1()
            .min_w_0()
            .p(px(12.0))
            .rounded(px(theme::RADIUS_LG))
            .border_1()
            .border_color(theme::color(if is_selected {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            }))
            .bg(theme::color(if is_selected {
                theme::BG_ACTIVE
            } else {
                theme::BG_CARD
            }))
            .when(!self.running, |s| {
                s.cursor_pointer().hover(|h| {
                    h.bg(theme::color(if is_selected {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_HOVER
                    }))
                })
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if this.running {
                        return;
                    }
                    this.selected = Some(idx);
                    cx.notify();
                    if event.click_count >= 2 {
                        this.launch_selected(cx);
                    }
                }),
            )
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(icon_box)
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .truncate()
                            .child(profile.name.clone()),
                    )
                    .child(badge_wrap),
            )
    }

    fn render_square_card(
        &self,
        idx: usize,
        profile: &AppProfile,
        icon: Option<Arc<RenderImage>>,
        is_selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let badges: Vec<_> = build_profile_badges(profile, self.dpi_percent)
            .into_iter()
            .take(2)
            .collect();

        let icon_box = div()
            .w(px(52.0))
            .h(px(52.0))
            .rounded(px(theme::RADIUS_LG))
            .bg(theme::color(theme::BG_BADGE))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .child(match icon {
                Some(render_img) => img(render_img).w(px(36.0)).h(px(36.0)).into_any_element(),
                None => div()
                    .text_size(px(20.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::color(theme::ACCENT))
                    .child(initial_char)
                    .into_any_element(),
            });

        let mut badge_wrap = div().flex().flex_wrap().justify_center().gap(px(4.0));
        for (label, highlight) in badges {
            badge_wrap = badge_wrap.child(badge_pill(label, highlight));
        }

        div()
            .id(("square-card", idx))
            .flex_1()
            .min_w_0()
            .h(px(154.0))
            .p(px(12.0))
            .rounded(px(theme::RADIUS_LG))
            .border_1()
            .border_color(theme::color(if is_selected {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            }))
            .bg(theme::color(if is_selected {
                theme::BG_ACTIVE
            } else {
                theme::BG_CARD
            }))
            .when(!self.running, |s| {
                s.cursor_pointer().hover(|h| {
                    h.bg(theme::color(if is_selected {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_HOVER
                    }))
                })
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if this.running {
                        return;
                    }
                    this.selected = Some(idx);
                    cx.notify();
                    if event.click_count >= 2 {
                        this.launch_selected(cx);
                    }
                }),
            )
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(icon_box)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .truncate()
                            .child(profile.name.clone()),
                    )
                    .child(badge_wrap),
            )
    }

    fn render_profile_row(
        &self,
        idx: usize,
        profile: &AppProfile,
        icon: Option<Arc<RenderImage>>,
        is_selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let badges = build_profile_badges(profile, self.dpi_percent);

        let icon_box = div()
            .w(px(36.0))
            .h(px(36.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(theme::color(theme::BG_BADGE))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .overflow_hidden()
            .child(match icon {
                Some(render_img) => img(render_img).w(px(28.0)).h(px(28.0)).into_any_element(),
                None => div()
                    .text_size(px(14.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::color(theme::ACCENT))
                    .child(initial_char)
                    .into_any_element(),
            });

        let mut badge_row = div().flex().items_center().gap(px(6.0)).flex_shrink_0();
        for (label, highlight) in badges {
            badge_row = badge_row.child(
                div()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(99.0))
                    .bg(theme::color(if highlight {
                        theme::ACCENT_SUBTLE
                    } else {
                        theme::BG_BADGE
                    }))
                    .text_size(px(11.0))
                    .text_color(theme::color(if highlight {
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_SECONDARY
                    }))
                    .child(label),
            );
        }

        div()
            .id(("profile-row", idx))
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(theme::RADIUS_MD))
            .border_1()
            .border_color(theme::color(if is_selected {
                theme::ACCENT
            } else {
                theme::BORDER_SUBTLE
            }))
            .bg(theme::color(if is_selected {
                theme::BG_ACTIVE
            } else {
                theme::BG_CARD
            }))
            .when(!self.running, |s| {
                s.cursor_pointer().hover(|h| {
                    h.bg(theme::color(if is_selected {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_HOVER
                    }))
                })
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if this.running {
                        return;
                    }
                    this.selected = Some(idx);
                    cx.notify();
                    if event.click_count >= 2 {
                        this.launch_selected(cx);
                    }
                }),
            )
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .min_w_0()
                    .flex_1()
                    .child(icon_box)
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::color(theme::TEXT_PRIMARY))
                                    .truncate()
                                    .child(profile.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::color(theme::TEXT_MUTED))
                                    .truncate()
                                    .child(profile.path.clone()),
                            ),
                    ),
            )
            .child(badge_row)
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let can_launch = self.selected.is_some() && !self.running;
        let selected_name = self
            .selected
            .and_then(|i| self.profiles.get(i))
            .map(|p| p.name.as_str());

        let button_label = if self.running {
            "実行中…".to_string()
        } else if let Some(name) = selected_name {
            format!("▶ 起動（{name}）")
        } else {
            "▶ 起動".to_string()
        };

        div()
            .px(px(16.0))
            .py(px(12.0))
            .bg(theme::color(theme::BG_SURFACE))
            .border_t_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .id("btn-launch")
                    .w_full()
                    .h(px(38.0))
                    .rounded(px(theme::RADIUS_MD))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .bg(theme::color(if can_launch {
                        theme::ACCENT
                    } else if self.running {
                        theme::BG_WARNING
                    } else {
                        theme::BG_BADGE
                    }))
                    .text_color(theme::color(if can_launch {
                        theme::TEXT_ON_ACCENT
                    } else if self.running {
                        theme::TEXT_WARNING
                    } else {
                        theme::TEXT_MUTED
                    }))
                    .when(can_launch, |s| {
                        s.cursor_pointer()
                            .hover(|h| h.bg(theme::color(theme::ACCENT_HOVER)))
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.launch_selected(cx)))
                    .child(button_label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .text_size(px(11.0))
                    .text_color(theme::color(theme::TEXT_MUTED))
                    .child(div().truncate().child(self.status.clone()))
                    .child(div().flex_shrink_0().child(format!(
                        "DPI {}% · {}",
                        self.dpi_percent, self.display_summary
                    ))),
            )
    }

    fn render_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.modal {
            ModalState::None => None,
            ModalState::ConfirmDelete(idx) => {
                let name = self
                    .profiles
                    .get(*idx)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                Some(self.render_delete_modal(name, cx).into_any_element())
            }
            ModalState::Edit(editor) => Some(self.render_edit_modal(editor, cx).into_any_element()),
        }
    }

    fn render_delete_modal(&self, name: String, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("delete-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(theme::overlay_scrim())
            .flex()
            .items_center()
            .justify_center()
            .p(px(20.0))
            .child(
                div()
                    .w(px(380.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_CARD))
                    .border_1()
                    .border_color(theme::color(theme::BORDER_STRONG))
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::color(theme::TEXT_PRIMARY))
                            .child("削除の確認"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(theme::color(theme::TEXT_SECONDARY))
                            .child(format!("「{name}」を削除しますか？")),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                tool_button("btn-del-cancel", "キャンセル", true, false)
                                    .on_click(cx.listener(|this, _, _, cx| this.cancel_modal(cx))),
                            )
                            .child(
                                tool_button("btn-del-ok", "削除する", true, true).on_click(
                                    cx.listener(|this, _, _, cx| this.confirm_delete(cx)),
                                ),
                            ),
                    ),
            )
    }

    fn render_edit_modal(
        &self,
        editor: &ProfileEditor,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let title = if editor.editing_index.is_some() {
            "設定を編集"
        } else {
            "アプリを追加"
        };
        let icon_el = div()
            .w(px(40.0))
            .h(px(40.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(theme::color(theme::BG_BADGE))
            .border_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .child(match &editor.icon_preview {
                Some(image) => img(Arc::clone(image))
                    .w(px(30.0))
                    .h(px(30.0))
                    .into_any_element(),
                None => div()
                    .text_size(px(14.0))
                    .text_color(theme::color(theme::TEXT_MUTED))
                    .child("VN")
                    .into_any_element(),
            });

        div()
            .id("edit-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(theme::overlay_scrim())
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.0))
            .child(
                div()
                    .w(px(540.0))
                    .max_h(px(520.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_CARD))
                    .border_1()
                    .border_color(theme::color(theme::BORDER_STRONG))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .px(px(18.0))
                            .py(px(12.0))
                            .bg(theme::color(theme::BG_SURFACE))
                            .border_b_1()
                            .border_color(theme::color(theme::BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::color(theme::TEXT_PRIMARY))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .id("btn-modal-close")
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(theme::RADIUS_SM))
                                    .text_size(px(13.0))
                                    .text_color(theme::color(theme::TEXT_MUTED))
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                                    .on_click(cx.listener(|this, _, _, cx| this.cancel_modal(cx)))
                                    .child("✕"),
                            ),
                    )
                    .child(self.render_edit_modal_body(editor, icon_el, cx))
                    .child(
                        div()
                            .px(px(18.0))
                            .py(px(12.0))
                            .bg(theme::color(theme::BG_SURFACE))
                            .border_t_1()
                            .border_color(theme::color(theme::BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::color(theme::TEXT_DANGER))
                                    .child(editor.error_message.clone().unwrap_or_default()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        tool_button("btn-edit-cancel", "キャンセル", true, false)
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.cancel_modal(cx)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("btn-edit-save")
                                            .h(px(30.0))
                                            .px(px(16.0))
                                            .rounded(px(theme::RADIUS_SM))
                                            .bg(theme::color(theme::ACCENT))
                                            .text_color(theme::color(theme::TEXT_ON_ACCENT))
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|h| h.bg(theme::color(theme::ACCENT_HOVER)))
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.save_editor(cx)),
                                            )
                                            .child("保存"),
                                    ),
                            ),
                    ),
            )
    }

    fn render_edit_modal_body(
        &self,
        editor: &ProfileEditor,
        icon_el: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let change_res = editor.change_resolution;
        let change_hz = editor.change_refresh_rate;
        let ignore_dpi = editor.ignore_dpi_scaling;

        div()
            .id("edit-modal-body")
            .flex_1()
            .overflow_y_scroll()
            .p(px(18.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(icon_el)
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(field_label("名前"))
                            .child(editor.name.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(field_label("アプリ (.exe / .lnk)"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().flex_1().child(editor.path.clone()))
                            .child(tool_button("btn-browse", "参照…", true, false).on_click(
                                cx.listener(|this, _, _, cx| this.browse_executable(cx)),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(field_label("起動引数"))
                    .child(editor.arguments.clone()),
            )
            .child(
                div()
                    .p(px(12.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(theme::color(theme::BG_SURFACE))
                    .border_1()
                    .border_color(theme::color(theme::BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                checkbox_row("chk-res", "解像度を変更する", change_res).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        if let ModalState::Edit(ed) = &mut this.modal {
                                            ed.change_resolution = !ed.change_resolution;
                                            let dis = !ed.change_resolution;
                                            ed.width.update(cx, |i, cx| i.set_disabled(dis, cx));
                                            ed.height.update(cx, |i, cx| i.set_disabled(dis, cx));
                                            cx.notify();
                                        }
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().w(px(84.0)).child(editor.width.clone()))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(theme::color(theme::TEXT_MUTED))
                                            .child("×"),
                                    )
                                    .child(div().w(px(84.0)).child(editor.height.clone())),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                checkbox_row("chk-hz", "リフレッシュレートを変更する", change_hz)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let ModalState::Edit(ed) = &mut this.modal {
                                            ed.change_refresh_rate = !ed.change_refresh_rate;
                                            let dis = !ed.change_refresh_rate;
                                            ed.refresh_rate
                                                .update(cx, |i, cx| i.set_disabled(dis, cx));
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().w(px(84.0)).child(editor.refresh_rate.clone()))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(theme::color(theme::TEXT_MUTED))
                                            .child("Hz"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(field_label("DPI スケーリング"))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(
                                        segment_button(
                                            "dpi-system",
                                            &format!("システム ({}%)", self.dpi_percent),
                                            !ignore_dpi,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                if let ModalState::Edit(ed) = &mut this.modal {
                                                    ed.ignore_dpi_scaling = false;
                                                    cx.notify();
                                                }
                                            }),
                                        ),
                                    )
                                    .child(
                                        segment_button("dpi-ignore", "無視 (100%)", ignore_dpi)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let ModalState::Edit(ed) = &mut this.modal {
                                                    ed.ignore_dpi_scaling = true;
                                                    cx.notify();
                                                }
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .pt(px(6.0))
                            .border_t_1()
                            .border_color(theme::color(theme::BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(field_label("復帰待機時間"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(div().w(px(84.0)).child(editor.restore_delay_ms.clone()))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(theme::color(theme::TEXT_MUTED))
                                            .child("ms"),
                                    ),
                            ),
                    ),
            )
    }
}

impl Render for LauncherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editor_preview(cx);
        let viewport_width = f32::from(window.viewport_size().width);

        let mut root = div()
            .id("launcher-root")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .bg(theme::color(theme::BG_BASE))
            .text_color(theme::color(theme::TEXT_PRIMARY))
            .flex()
            .flex_col()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.handle_file_drop(paths, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && !matches!(this.modal, ModalState::None) {
                    this.cancel_modal(cx);
                }
            }))
            .child(self.render_toolbar(cx));

        if let Some((msg, is_error)) = &self.banner {
            root = root.child(
                div()
                    .px(px(16.0))
                    .py(px(8.0))
                    .bg(theme::color(if *is_error {
                        theme::BG_DANGER_HOVER
                    } else {
                        theme::BG_WARNING
                    }))
                    .border_b_1()
                    .border_color(theme::color(theme::BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme::color(if *is_error {
                                theme::TEXT_PRIMARY
                            } else {
                                theme::TEXT_WARNING
                            }))
                            .child(msg.clone()),
                    )
                    .child(
                        div()
                            .id("btn-banner-close")
                            .px(px(6.0))
                            .text_size(px(12.0))
                            .text_color(theme::color(theme::TEXT_SECONDARY))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.banner = None;
                                cx.notify();
                            }))
                            .child("✕"),
                    ),
            );
        }

        root = root
            .child(self.render_list(viewport_width, cx))
            .child(self.render_footer(cx));

        if let Some(modal) = self.render_modal(cx) {
            root = root.child(modal);
        }

        root
    }
}

fn run_launch_sequence(profile: AppProfile, tx: &std::sync::mpsc::Sender<LaunchEvent>) {
    let launch_info = LaunchInfo::resolve(&profile.path, &profile.arguments);
    let changes_display_mode = profile.change_resolution || profile.change_refresh_rate;
    let original = match DisplayMode::current() {
        Ok(mode) => mode,
        Err(err) => {
            let _ = tx.send(LaunchEvent::Finished {
                error: Some(err),
                restore_error: None,
            });
            return;
        }
    };

    let mut dpi_guard: Option<DpiOverrideGuard> = None;
    let mut run_error: Option<String> = None;

    let result: Result<(), String> = (|| {
        if changes_display_mode {
            let _ = tx.send(LaunchEvent::Status(
                "表示モードを切り替えています…".to_string(),
            ));
            DisplayMode::change_to(
                if profile.change_resolution {
                    profile.width
                } else {
                    0
                },
                if profile.change_resolution {
                    profile.height
                } else {
                    0
                },
                if profile.change_refresh_rate {
                    profile.refresh_rate
                } else {
                    0
                },
            )?;
        }

        if profile.ignore_dpi_scaling {
            dpi_guard = Some(DpiOverrideGuard::apply_ignore_scaling(
                &launch_info.target_path,
            )?);
        }

        let existing_pids = process::capture_pids(&launch_info.target_path);
        let launched = launch_shell_execute(&launch_info)?;
        let _ = tx.send(LaunchEvent::Status(format!("{} を実行中", profile.name)));
        process::wait_for_target(&launch_info.target_path, &existing_pids, launched);
        Ok(())
    })();

    if let Err(err) = result {
        run_error = Some(err);
    }

    if let Some(mut guard) = dpi_guard {
        guard.restore();
    }

    let mut restore_error = None;
    if changes_display_mode {
        let _ = tx.send(LaunchEvent::Status(
            "元の表示モードへ戻しています…".to_string(),
        ));
        if profile.restore_delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(profile.restore_delay_ms as u64));
        }
        if let Err(err) = original.restore() {
            restore_error = Some(err);
        }
    }

    let _ = tx.send(LaunchEvent::Finished {
        error: run_error,
        restore_error,
    });
}

fn load_icons_for_profiles(profiles: &[AppProfile]) -> Vec<Option<Arc<RenderImage>>> {
    profiles
        .iter()
        .map(|p| {
            let info = LaunchInfo::resolve(&p.path, &p.arguments);
            extract_icon_image(&info.icon_path)
        })
        .collect()
}

fn build_profile_badges(profile: &AppProfile, dpi_percent: u32) -> Vec<(String, bool)> {
    let mut badges = Vec::new();
    if profile.change_resolution {
        badges.push((format!("{}×{}", profile.width, profile.height), true));
    }
    if profile.change_refresh_rate {
        badges.push((format!("{} Hz", profile.refresh_rate), true));
    }
    if !profile.change_resolution && !profile.change_refresh_rate {
        badges.push((profile.display_mode_summary(), false));
    }
    if profile.ignore_dpi_scaling {
        badges.push(("DPI 無視".to_string(), true));
    } else {
        badges.push((profile.dpi_summary(dpi_percent), false));
    }
    badges
}

fn parse_clamped_i32(raw: &str, default: i32, min: i32, max: i32) -> i32 {
    raw.trim().parse::<i32>().unwrap_or(default).clamp(min, max)
}

fn badge_pill(label: String, highlight: bool) -> impl IntoElement {
    div()
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(99.0))
        .bg(theme::color(if highlight {
            theme::ACCENT_SUBTLE
        } else {
            theme::BG_BADGE
        }))
        .text_size(px(11.0))
        .text_color(theme::color(if highlight {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        }))
        .child(label)
}

fn view_mode_button(
    id: &'static str,
    active: bool,
    icon: impl IntoElement,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(26.0))
        .h(px(24.0))
        .rounded(px(4.0))
        .bg(theme::color(if active {
            theme::ACCENT_SUBTLE
        } else {
            theme::BG_INPUT
        }))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(!active, |s| {
            s.hover(|h| h.bg(theme::color(theme::BG_HOVER)))
        })
        .child(icon)
}

fn icon_wide_cards(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    });
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c)),
        )
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(6.0)).h(px(4.0)).rounded(px(1.0)).bg(c)),
        )
}

fn icon_square_cards(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    });
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c)),
        )
        .child(
            div()
                .flex()
                .gap(px(2.0))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c))
                .child(div().w(px(5.0)).h(px(5.0)).rounded(px(1.0)).bg(c)),
        )
}

fn icon_slim_list(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    });
    div()
        .flex()
        .flex_col()
        .gap(px(2.5))
        .child(div().w(px(13.0)).h(px(2.0)).rounded(px(1.0)).bg(c))
        .child(div().w(px(13.0)).h(px(2.0)).rounded(px(1.0)).bg(c))
        .child(div().w(px(13.0)).h(px(2.0)).rounded(px(1.0)).bg(c))
}

fn field_label(text: &'static str) -> impl IntoElement {
    div()
        .text_size(px(12.0))
        .text_color(theme::color(theme::TEXT_SECONDARY))
        .child(text)
}

fn tool_button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(theme::RADIUS_SM))
        .bg(theme::color(theme::BG_BADGE))
        .border_1()
        .border_color(theme::color(theme::BORDER_SUBTLE))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .text_color(theme::color(if !enabled {
            theme::TEXT_MUTED
        } else if danger {
            theme::TEXT_DANGER
        } else {
            theme::TEXT_PRIMARY
        }))
        .when(enabled, |s| {
            s.cursor_pointer().hover(move |h| {
                h.bg(theme::color(if danger {
                    theme::BG_DANGER_HOVER
                } else {
                    theme::BG_HOVER
                }))
            })
        })
        .child(label)
}

fn checkbox_row(id: &'static str, label: &'static str, checked: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .child(
            div()
                .w(px(16.0))
                .h(px(16.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(theme::color(if checked {
                    theme::ACCENT
                } else {
                    theme::BORDER_STRONG
                }))
                .bg(theme::color(if checked {
                    theme::ACCENT
                } else {
                    theme::BG_INPUT
                }))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .text_color(theme::color(theme::TEXT_ON_ACCENT))
                .child(if checked { "✓" } else { "" }),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme::color(theme::TEXT_PRIMARY))
                .child(label),
        )
}

fn segment_button(id: &'static str, label: &str, active: bool) -> gpui::Stateful<gpui::Div> {
    let label: SharedString = label.to_string().into();
    div()
        .id(id)
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(theme::RADIUS_SM))
        .border_1()
        .border_color(theme::color(if active {
            theme::ACCENT
        } else {
            theme::BORDER_SUBTLE
        }))
        .bg(theme::color(if active {
            theme::ACCENT_SUBTLE
        } else {
            theme::BG_INPUT
        }))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .text_color(theme::color(if active {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_MUTED
        }))
        .cursor_pointer()
        .child(label)
}
