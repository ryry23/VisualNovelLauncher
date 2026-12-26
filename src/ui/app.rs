use super::runtime::{self, AppRuntime};
use super::text_input::TextInput;
use super::theme;
use crate::model::{AppProfile, ProfileStore};
use crate::win32::display::DisplayMode;
use crate::win32::dpi::current_dpi_percent;
use crate::win32::icon::extract_icon_image;
use crate::win32::launch::LaunchInfo;
use gpui::{
    AnyElement, ClickEvent, Context, Entity, ExternalPaths, FocusHandle, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, Pixels, Point, Render, RenderImage, SharedString, Window,
    WindowControlArea, div, img, prelude::*, px,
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

#[derive(Clone)]
struct DraggedProfile {
    index: usize,
    name: String,
    path: String,
    icon: Option<Arc<RenderImage>>,
    badges: Vec<(String, bool)>,
    view_mode: ViewMode,
    card_width: f32,
}

struct DragPreview(DraggedProfile);

impl Render for DragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.0;
        let initial_char = d.name.chars().next().unwrap_or('V').to_string();

        match d.view_mode {
            ViewMode::WideCard => {
                let mut badge_wrap = div().flex().flex_wrap().gap(px(5.0));
                for (label, highlight) in &d.badges {
                    badge_wrap = badge_wrap.child(badge_pill(label.clone(), *highlight));
                }
                div()
                    .w(px(d.card_width))
                    .p(px(12.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_ACTIVE))
                    .border_1()
                    .border_color(theme::color(theme::ACCENT))
                    .shadow_xl()
                    .opacity(0.92)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(profile_icon_box(
                        d.icon.as_ref(),
                        &initial_char,
                        44.0,
                        32.0,
                        16.0,
                    ))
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
                                    .child(d.name.clone()),
                            )
                            .child(badge_wrap),
                    )
            }
            ViewMode::SquareCard => {
                let mut badge_wrap = div().flex().flex_wrap().justify_center().gap(px(4.0));
                for (label, highlight) in d.badges.iter().take(2) {
                    badge_wrap = badge_wrap.child(badge_pill(label.clone(), *highlight));
                }
                div()
                    .w(px(d.card_width))
                    .h(px(154.0))
                    .p(px(12.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(theme::color(theme::BG_ACTIVE))
                    .border_1()
                    .border_color(theme::color(theme::ACCENT))
                    .shadow_xl()
                    .opacity(0.92)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(profile_icon_box(
                        d.icon.as_ref(),
                        &initial_char,
                        52.0,
                        36.0,
                        20.0,
                    ))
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
                                    .child(d.name.clone()),
                            )
                            .child(badge_wrap),
                    )
            }
            ViewMode::SlimList => {
                let mut badge_row = div().flex().items_center().gap(px(6.0)).flex_shrink_0();
                for (label, highlight) in &d.badges {
                    badge_row = badge_row.child(badge_pill(label.clone(), *highlight));
                }
                div()
                    .w(px(d.card_width))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(theme::color(theme::BG_ACTIVE))
                    .border_1()
                    .border_color(theme::color(theme::ACCENT))
                    .shadow_xl()
                    .opacity(0.92)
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
                            .child(profile_icon_box(
                                d.icon.as_ref(),
                                &initial_char,
                                36.0,
                                28.0,
                                14.0,
                            ))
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
                                            .child(d.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(theme::color(theme::TEXT_MUTED))
                                            .truncate()
                                            .child(d.path.clone()),
                                    ),
                            ),
                    )
                    .child(badge_row)
            }
        }
    }
}

struct ContextMenuState {
    index: usize,
    position: Point<Pixels>,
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

pub struct LauncherApp {
    focus_handle: FocusHandle,
    store: ProfileStore,
    profiles: Vec<AppProfile>,
    icons: Vec<Option<Arc<RenderImage>>>,
    icon_generation: u64,
    selected: Option<usize>,
    view_mode: ViewMode,
    running: bool,
    status: String,
    banner: Option<(String, bool)>,
    dpi_percent: u32,
    display_summary: String,
    modal: ModalState,
    context_menu: Option<ContextMenuState>,
    app_menu_open: bool,
    drop_queue: VecDeque<PathBuf>,
}

impl LauncherApp {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = ProfileStore::default_portable();
        let (profiles, banner) = match store.load() {
            Ok(list) => (list, None),
            Err(err) => (Vec::new(), Some((err, true))),
        };
        let icons = vec![None; profiles.len()];
        let selected = (!profiles.is_empty()).then_some(0);
        let dpi_percent = current_dpi_percent();
        let display_summary = DisplayMode::current()
            .map(|m| m.summary())
            .unwrap_or_else(|_| "表示モード取得不可".to_string());
        let (running, status) = {
            let rt = cx.global::<AppRuntime>();
            (rt.is_running(), rt.running_status.clone())
        };

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            store,
            profiles,
            icons,
            icon_generation: 0,
            selected,
            view_mode: ViewMode::WideCard,
            running,
            status,
            banner,
            dpi_percent,
            display_summary,
            modal: ModalState::None,
            context_menu: None,
            app_menu_open: false,
            drop_queue: VecDeque::new(),
        };
        app.reload_icons(cx);
        app
    }

    pub fn sync_from_runtime(&mut self, cx: &mut Context<Self>) {
        let (running, status) = {
            let rt = cx.global::<AppRuntime>();
            (rt.is_running(), rt.running_status.clone())
        };
        self.running = running;
        self.status = status;
        cx.notify();
    }

    pub fn on_launch_finished(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.running = false;
        self.status = "アプリを選択してください".to_string();
        self.display_summary = DisplayMode::current()
            .map(|m| m.summary())
            .unwrap_or_else(|_| self.display_summary.clone());
        if let Some(err) = error {
            self.banner = Some((err, true));
        }
        cx.notify();
    }

    pub fn show_banner(&mut self, message: String, is_error: bool, cx: &mut Context<Self>) {
        self.banner = Some((message, is_error));
        cx.notify();
    }

    pub fn allow_window_close(&mut self, cx: &mut Context<Self>) -> bool {
        let minimize_to_tray = {
            let rt = cx.global::<AppRuntime>();
            rt.settings.minimize_to_tray_on_close && rt.tray.is_some()
        };
        if minimize_to_tray {
            self.app_menu_open = false;
            self.context_menu = None;
            return true;
        }
        if self.running {
            self.banner = Some((
                "起動したアプリを終了してから閉じてください。".to_string(),
                false,
            ));
            cx.notify();
            false
        } else {
            cx.global_mut::<AppRuntime>().quitting = true;
            true
        }
    }

    fn save_profiles(&mut self) {
        if let Err(err) = self.store.save(&self.profiles) {
            self.banner = Some((err, true));
        }
    }

    fn reload_icons(&mut self, cx: &mut Context<Self>) {
        self.icon_generation = self.icon_generation.wrapping_add(1);
        let generation = self.icon_generation;
        if self.profiles.is_empty() {
            self.icons.clear();
            return;
        }
        let profiles = self.profiles.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let icons = load_icons_for_profiles(&profiles);
            let _ = tx.send(icons);
        });
        cx.spawn(async move |this, cx| {
            loop {
                match rx.try_recv() {
                    Ok(icons) => {
                        let _ = this.update(cx, |app, cx| {
                            if app.icon_generation == generation {
                                app.icons = icons;
                                cx.notify();
                            }
                        });
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(25))
                            .await;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                }
            }
        })
        .detach();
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

        let editing_index = editor.editing_index;
        let existing_last_launched_at = editing_index
            .and_then(|idx| self.profiles.get(idx))
            .and_then(|p| p.last_launched_at.clone());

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
            last_launched_at: existing_last_launched_at,
        };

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
        self.reload_icons(cx);
        self.open_next_dropped(cx);
        cx.notify();
    }

    fn cancel_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = ModalState::None;
        self.open_next_dropped(cx);
        cx.notify();
    }

    fn reorder_profile(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if self.running || from == to || from >= self.profiles.len() || to >= self.profiles.len() {
            return;
        }
        let profile = self.profiles.remove(from);
        self.profiles.insert(to, profile);
        if from < self.icons.len() && to <= self.icons.len() {
            let icon = self.icons.remove(from);
            self.icons.insert(to.min(self.icons.len()), icon);
        }
        self.icon_generation = self.icon_generation.wrapping_add(1);
        self.selected = Some(to);
        self.context_menu = None;
        self.save_profiles();
        cx.notify();
    }

    fn bind_item_interactions(
        &self,
        el: gpui::Stateful<gpui::Div>,
        drag_data: DraggedProfile,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let running = self.running;
        let idx = drag_data.index;
        el.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _event: &MouseDownEvent, _, cx| {
                if this.running {
                    return;
                }
                this.context_menu = None;
                this.selected = Some(idx);
                cx.notify();
            }),
        )
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if this.running {
                return;
            }
            if event.click_count() >= 2 {
                this.selected = Some(idx);
                this.launch_selected(window, cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if this.running {
                    return;
                }
                this.selected = Some(idx);
                this.context_menu = Some(ContextMenuState {
                    index: idx,
                    position: event.position,
                });
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .when(!running, |s| {
            s.on_drag(drag_data, |drag, _, _, cx| {
                cx.new(|_| DragPreview(drag.clone()))
            })
            .drag_over::<DraggedProfile>(|style, _, _, _| {
                style.border_color(theme::color(theme::TEXT_WARNING))
            })
            .on_drop(cx.listener(move |this, dragged: &DraggedProfile, _, cx| {
                this.reorder_profile(dragged.index, idx, cx);
            }))
        })
    }

    fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        if let ModalState::ConfirmDelete(idx) = self.modal
            && idx < self.profiles.len()
        {
            self.profiles.remove(idx);
            if idx < self.icons.len() {
                self.icons.remove(idx);
            }
            self.icon_generation = self.icon_generation.wrapping_add(1);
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

    fn launch_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        cx.stop_active_drag(window);
        let Some(selected_idx) = self.selected else {
            return;
        };
        let Some(profile) = self.profiles.get(selected_idx).cloned() else {
            return;
        };
        if let Err(err) = runtime::start_launch(selected_idx, profile, cx) {
            self.banner = Some((err, true));
            cx.notify();
            return;
        }
        self.profiles[selected_idx].last_launched_at =
            Some(crate::win32::current_local_timestamp());
        self.banner = None;
        self.sync_from_runtime(cx);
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
        let menu_open = self.app_menu_open;
        div()
            .h(px(36.0))
            .pl(px(6.0))
            .pr(px(4.0))
            .bg(theme::color(theme::BG_SURFACE))
            .border_b_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id("btn-app-menu")
                    .w(px(28.0))
                    .h(px(24.0))
                    .rounded(px(theme::RADIUS_SM))
                    .bg(theme::color(if menu_open {
                        theme::BG_ACTIVE
                    } else {
                        theme::BG_SURFACE
                    }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        this.app_menu_open = !this.app_menu_open;
                        cx.notify();
                    }))
                    .child(icon_hamburger(menu_open)),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .flex_shrink_0()
                    .child(self.render_view_mode_switcher(cx))
                    .child(
                        div()
                            .id("btn-add")
                            .w(px(26.0))
                            .h(px(24.0))
                            .rounded(px(theme::RADIUS_SM))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.0))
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
                                    this.context_menu = None;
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
                            .child("+"),
                    )
                    .child(
                        div()
                            .ml(px(2.0))
                            .pl(px(6.0))
                            .border_l_1()
                            .border_color(theme::color(theme::BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(window_control_button("win-min", "─", false).on_click(
                                |_, window, _| {
                                    window.minimize_window();
                                },
                            ))
                            .child(window_control_button("win-max", "□", false).on_click(
                                |_, window, _| {
                                    window.zoom_window();
                                },
                            ))
                            .child(window_control_button("win-close", "✕", true).on_click(
                                cx.listener(|this, _, window, cx| {
                                    if this.allow_window_close(cx) {
                                        window.remove_window();
                                    }
                                }),
                            )),
                    ),
            )
    }

    fn render_list(&self, viewport_width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div()
            .id("profile-list")
            .flex_1()
            .overflow_y_scroll()
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0));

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
                            .child(
                                "右上の「+」または .exe / .lnk をドラッグ＆ドロップしてください",
                            ),
                    ),
            );
            return list;
        }

        let inner_width = (viewport_width - 28.0).max(200.0);
        match self.view_mode {
            ViewMode::SlimList => {
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let is_selected = self.selected == Some(idx);
                    let icon = self.icons.get(idx).and_then(Clone::clone);
                    list = list.child(self.render_profile_row(
                        idx,
                        profile,
                        icon,
                        is_selected,
                        inner_width,
                        cx,
                    ));
                }
            }
            ViewMode::WideCard => {
                let cols = if viewport_width >= 960.0 {
                    3u16
                } else if viewport_width >= 560.0 {
                    2u16
                } else {
                    1u16
                };
                let card_width =
                    ((inner_width - 10.0 * f32::from(cols - 1)) / f32::from(cols)).max(160.0);
                let mut grid = div().grid().grid_cols(cols).gap(px(10.0));
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let is_selected = self.selected == Some(idx);
                    let icon = self.icons.get(idx).and_then(Clone::clone);
                    grid = grid.child(self.render_wide_card(
                        idx,
                        profile,
                        icon,
                        is_selected,
                        card_width,
                        cx,
                    ));
                }
                list = list.child(grid);
            }
            ViewMode::SquareCard => {
                let cols = ((viewport_width - 28.0) / 160.0).floor().clamp(3.0, 5.0) as u16;
                let card_width =
                    ((inner_width - 10.0 * f32::from(cols - 1)) / f32::from(cols)).max(120.0);
                let mut grid = div().grid().grid_cols(cols).gap(px(10.0));
                for (idx, profile) in self.profiles.iter().enumerate() {
                    let is_selected = self.selected == Some(idx);
                    let icon = self.icons.get(idx).and_then(Clone::clone);
                    grid = grid.child(self.render_square_card(
                        idx,
                        profile,
                        icon,
                        is_selected,
                        card_width,
                        cx,
                    ));
                }
                list = list.child(grid);
            }
        }

        list
    }

    fn render_wide_card(
        &self,
        idx: usize,
        profile: &AppProfile,
        icon: Option<Arc<RenderImage>>,
        is_selected: bool,
        card_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let badges = build_profile_badges(profile, self.dpi_percent);
        let drag_data = DraggedProfile {
            index: idx,
            name: profile.name.clone(),
            path: profile.path.clone(),
            icon: icon.clone(),
            badges: badges.clone(),
            view_mode: ViewMode::WideCard,
            card_width,
        };

        let icon_box = profile_icon_box(icon.as_ref(), &initial_char, 44.0, 32.0, 16.0);

        let mut badge_wrap = div().flex().flex_wrap().gap(px(5.0));
        for (label, highlight) in badges {
            badge_wrap = badge_wrap.child(badge_pill(label, highlight));
        }

        let card = div()
            .id(("wide-card", idx))
            .w_full()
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
            });

        self.bind_item_interactions(card, drag_data, cx)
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
        card_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let all_badges = build_profile_badges(profile, self.dpi_percent);
        let drag_data = DraggedProfile {
            index: idx,
            name: profile.name.clone(),
            path: profile.path.clone(),
            icon: icon.clone(),
            badges: all_badges.clone(),
            view_mode: ViewMode::SquareCard,
            card_width,
        };
        let badges: Vec<_> = all_badges.into_iter().take(2).collect();

        let icon_box = profile_icon_box(icon.as_ref(), &initial_char, 52.0, 36.0, 20.0);

        let mut badge_wrap = div().flex().flex_wrap().justify_center().gap(px(4.0));
        for (label, highlight) in badges {
            badge_wrap = badge_wrap.child(badge_pill(label, highlight));
        }

        let card = div()
            .id(("square-card", idx))
            .w_full()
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
            });

        self.bind_item_interactions(card, drag_data, cx)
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
        row_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let initial_char = profile.name.chars().next().unwrap_or('V').to_string();
        let badges = build_profile_badges(profile, self.dpi_percent);
        let drag_data = DraggedProfile {
            index: idx,
            name: profile.name.clone(),
            path: profile.path.clone(),
            icon: icon.clone(),
            badges: badges.clone(),
            view_mode: ViewMode::SlimList,
            card_width: row_width,
        };

        let icon_box = profile_icon_box(icon.as_ref(), &initial_char, 36.0, 28.0, 14.0);

        let mut badge_row = div().flex().items_center().gap(px(6.0)).flex_shrink_0();
        for (label, highlight) in badges {
            badge_row = badge_row.child(badge_pill(label, highlight));
        }

        let row = div()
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
            });

        self.bind_item_interactions(row, drag_data, cx)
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
        let selected_profile = self.selected.and_then(|i| self.profiles.get(i));

        let status_text = if self.running {
            self.status.clone()
        } else if let Some(profile) = selected_profile {
            profile.path.clone()
        } else {
            "アプリを選択してください".to_string()
        };

        let button_label = if self.running {
            "実行中…"
        } else {
            "▶ 起動"
        };

        div()
            .px(px(12.0))
            .py(px(6.0))
            .bg(theme::color(theme::BG_SURFACE))
            .border_t_1()
            .border_color(theme::color(theme::BORDER_SUBTLE))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .text_size(px(11.0))
                    .text_color(theme::color(if self.running {
                        theme::TEXT_WARNING
                    } else {
                        theme::TEXT_MUTED
                    }))
                    .truncate()
                    .child(status_text),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme::color(theme::TEXT_MUTED))
                            .child(format!(
                                "DPI {}% · {}",
                                self.dpi_percent, self.display_summary
                            )),
                    )
                    .child(
                        div()
                            .id("btn-launch")
                            .h(px(26.0))
                            .px(px(12.0))
                            .rounded(px(theme::RADIUS_SM))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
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
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.launch_selected(window, cx);
                            }))
                            .child(button_label),
                    ),
            )
    }

    fn render_app_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.app_menu_open {
            return None;
        }
        let minimize_to_tray = cx.global::<AppRuntime>().settings.minimize_to_tray_on_close;
        let is_running = self.running;

        Some(
            div()
                .id("app-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.app_menu_open = false;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.app_menu_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("app-menu-popup")
                        .absolute()
                        .left(px(6.0))
                        .top(px(38.0))
                        .w(px(268.0))
                        .p(px(5.0))
                        .rounded(px(theme::RADIUS_MD))
                        .bg(theme::color(theme::BG_CARD))
                        .border_1()
                        .border_color(theme::color(theme::BORDER_STRONG))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .id("app-menu-minimize-to-tray")
                                .px(px(8.0))
                                .py(px(6.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .hover(|h| h.bg(theme::color(theme::BG_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let next = !minimize_to_tray;
                                    if let Err(err) = runtime::set_minimize_to_tray(next, cx) {
                                        this.banner = Some((err, true));
                                    }
                                    cx.notify();
                                }))
                                .child(checkbox_row(
                                    "chk-minimize-to-tray",
                                    "ウィンドウ終了時にタスクトレイに収納",
                                    minimize_to_tray,
                                )),
                        )
                        .child(
                            div()
                                .my(px(2.0))
                                .h(px(1.0))
                                .bg(theme::color(theme::BORDER_SUBTLE)),
                        )
                        .child(
                            div()
                                .id("app-menu-quit")
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .text_size(px(12.0))
                                .text_color(theme::color(if is_running {
                                    theme::TEXT_MUTED
                                } else {
                                    theme::TEXT_DANGER
                                }))
                                .when(!is_running, |s| {
                                    s.cursor_pointer()
                                        .hover(|h| h.bg(theme::color(theme::BG_DANGER_HOVER)))
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.app_menu_open = false;
                                    runtime::request_quit_app(cx);
                                }))
                                .child("アプリを終了"),
                        ),
                )
                .into_any_element(),
        )
    }

    fn render_context_menu(
        &self,
        viewport_width: f32,
        viewport_height: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.context_menu.as_ref()?;
        let idx = menu.index;
        if idx >= self.profiles.len() || self.running {
            return None;
        }
        let menu_w = 156.0f32;
        let menu_h = 114.0f32;
        let left = f32::from(menu.position.x)
            .min((viewport_width - menu_w - 8.0).max(8.0))
            .max(8.0);
        let top = f32::from(menu.position.y)
            .min((viewport_height - menu_h - 8.0).max(8.0))
            .max(8.0);

        Some(
            div()
                .id("context-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("context-menu-popup")
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(menu_w))
                        .p(px(4.0))
                        .rounded(px(theme::RADIUS_MD))
                        .bg(theme::color(theme::BG_CARD))
                        .border_1()
                        .border_color(theme::color(theme::BORDER_STRONG))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .child(
                            context_menu_item("ctx-launch", "▶", "起動", false).on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.context_menu = None;
                                    this.selected = Some(idx);
                                    this.launch_selected(window, cx);
                                }),
                            ),
                        )
                        .child(context_menu_item("ctx-edit", "✎", "編集", false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                if let Some(p) = this.profiles.get(idx).cloned() {
                                    this.open_editor(Some(idx), p, cx);
                                }
                            }),
                        ))
                        .child(
                            div()
                                .my(px(2.0))
                                .h(px(1.0))
                                .bg(theme::color(theme::BORDER_SUBTLE)),
                        )
                        .child(
                            div()
                                .id("ctx-delete")
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(theme::color(theme::TEXT_DANGER))
                                .cursor_pointer()
                                .hover(|h| h.bg(theme::color(theme::BG_DANGER_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.context_menu = None;
                                    this.modal = ModalState::ConfirmDelete(idx);
                                    cx.notify();
                                }))
                                .child(icon_trash())
                                .child("削除"),
                        ),
                )
                .into_any_element(),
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
        let viewport_size = window.viewport_size();
        let viewport_width = f32::from(viewport_size.width);
        let viewport_height = f32::from(viewport_size.height);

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
                if event.keystroke.key == "escape" {
                    if this.app_menu_open {
                        this.app_menu_open = false;
                        cx.notify();
                    } else if this.context_menu.is_some() {
                        this.context_menu = None;
                        cx.notify();
                    } else if !matches!(this.modal, ModalState::None) {
                        this.cancel_modal(cx);
                    }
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

        if let Some(menu) = self.render_app_menu(cx) {
            root = root.child(menu);
        }

        if let Some(menu) = self.render_context_menu(viewport_width, viewport_height, cx) {
            root = root.child(menu);
        }

        if let Some(modal) = self.render_modal(cx) {
            root = root.child(modal);
        }

        root
    }
}

pub(crate) fn load_icons_for_profiles(profiles: &[AppProfile]) -> Vec<Option<Arc<RenderImage>>> {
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

fn profile_icon_box(
    icon: Option<&Arc<RenderImage>>,
    initial_char: &str,
    box_size: f32,
    img_size: f32,
    font_size: f32,
) -> impl IntoElement {
    let radius = if box_size >= 50.0 {
        theme::RADIUS_LG
    } else {
        theme::RADIUS_MD
    };
    div()
        .w(px(box_size))
        .h(px(box_size))
        .rounded(px(radius))
        .bg(theme::color(theme::BG_BADGE))
        .border_1()
        .border_color(theme::color(theme::BORDER_SUBTLE))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .overflow_hidden()
        .child(match icon {
            Some(render_img) => img(Arc::clone(render_img))
                .w(px(img_size))
                .h(px(img_size))
                .into_any_element(),
            None => div()
                .text_size(px(font_size))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::color(theme::ACCENT))
                .child(initial_char.to_string())
                .into_any_element(),
        })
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

fn window_control_button(
    id: &'static str,
    glyph: &'static str,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(28.0))
        .h(px(26.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .text_color(theme::color(theme::TEXT_SECONDARY))
        .cursor_pointer()
        .hover(move |h| {
            h.bg(theme::color(if danger {
                theme::BG_DANGER_HOVER
            } else {
                theme::BG_HOVER
            }))
            .text_color(theme::color(theme::TEXT_PRIMARY))
        })
        .child(glyph)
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

fn icon_hamburger(active: bool) -> impl IntoElement {
    let c = theme::color(if active {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    });
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(div().w(px(14.0)).h(px(1.5)).rounded(px(1.0)).bg(c))
        .child(div().w(px(14.0)).h(px(1.5)).rounded(px(1.0)).bg(c))
        .child(div().w(px(14.0)).h(px(1.5)).rounded(px(1.0)).bg(c))
}

fn context_menu_item(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    danger: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(12.0))
        .text_color(theme::color(if danger {
            theme::TEXT_DANGER
        } else {
            theme::TEXT_PRIMARY
        }))
        .cursor_pointer()
        .hover(move |h| {
            h.bg(theme::color(if danger {
                theme::BG_DANGER_HOVER
            } else {
                theme::BG_HOVER
            }))
        })
        .child(div().w(px(13.0)).text_center().child(glyph))
        .child(label)
}

fn icon_trash() -> impl IntoElement {
    let c = theme::color(theme::TEXT_DANGER);
    div()
        .w(px(13.0))
        .h(px(13.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(1.0))
        .child(div().w(px(5.0)).h(px(1.5)).rounded(px(0.5)).bg(c))
        .child(div().w(px(11.0)).h(px(1.5)).rounded(px(0.5)).bg(c))
        .child(
            div()
                .w(px(8.0))
                .h(px(7.0))
                .rounded_b(px(1.5))
                .border_1()
                .border_t_0()
                .border_color(c),
        )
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
