use crate::components::context_menu::ContextMenuState;
use crate::components::modal_profile::ProfileEditor;
use crate::components::profile_card::ViewMode;
use crate::components::widgets::{load_render_icons_for_profiles, to_render_image};
use crate::runtime::{self, AppRuntime};
use crate::text_input::TextInput;
use crate::theme;
use gpui::{
    AnyElement, Context, ExternalPaths, FocusHandle, IntoElement, KeyDownEvent, Render,
    RenderImage, Window, div, prelude::*, px,
};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use vnl_domain::{AppProfile, LaunchState, parse_clamped_i32, reorder_profiles};

pub(crate) enum ModalState {
    None,
    Edit(Box<ProfileEditor>),
    ConfirmDelete(usize),
}

pub struct LauncherApp {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) profiles: Vec<AppProfile>,
    pub(crate) icons: Vec<Option<Arc<RenderImage>>>,
    pub(crate) icon_generation: u64,
    pub(crate) selected: Option<usize>,
    pub(crate) view_mode: ViewMode,
    pub(crate) running: bool,
    pub(crate) status: String,
    pub(crate) banner: Option<(String, bool)>,
    pub(crate) dpi_percent: u32,
    pub(crate) display_summary: String,
    pub(crate) modal: ModalState,
    pub(crate) context_menu: Option<ContextMenuState>,
    pub(crate) app_menu_open: bool,
    pub(crate) drop_queue: VecDeque<PathBuf>,
}

impl LauncherApp {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
        let (profiles, banner) = match services.storage.load_profiles() {
            Ok(list) => (list, None),
            Err(err) => (Vec::new(), Some((err, true))),
        };
        let icons = vec![None; profiles.len()];
        let selected = (!profiles.is_empty()).then_some(0);
        let dpi_percent = services.dpi.current_dpi_percent();
        let display_summary = services
            .display
            .current()
            .map(|m| m.summary())
            .unwrap_or_else(|_| "表示モード取得不可".to_string());
        let (running, status) = {
            let rt = cx.global::<AppRuntime>();
            (rt.is_running(), rt.status_text())
        };

        let mut app = Self {
            focus_handle: cx.focus_handle(),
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
            (rt.is_running(), rt.status_text())
        };
        self.running = running;
        self.status = status;
        cx.notify();
    }

    pub fn on_launch_finished(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
        self.running = false;
        self.status = LaunchState::IDLE_STATUS.to_string();
        self.display_summary = services
            .display
            .current()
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

    fn save_profiles(&mut self, cx: &mut Context<Self>) {
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
        if let Err(err) = services.storage.save_profiles(&self.profiles) {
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
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let icons = load_render_icons_for_profiles(&services, &profiles);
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

    pub(crate) fn open_editor(
        &mut self,
        editing_index: Option<usize>,
        initial: AppProfile,
        cx: &mut Context<Self>,
    ) {
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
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
            let info = services
                .target_resolver
                .resolve(&initial.path, &initial.arguments);
            services
                .icon
                .extract_icon(&info.icon_path)
                .and_then(to_render_image)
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
            let services = Arc::clone(&cx.global::<AppRuntime>().services);
            let path_str = path.to_string_lossy().into_owned();
            let info = services.target_resolver.resolve(&path_str, "");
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
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
        let valid: Vec<PathBuf> = paths
            .paths()
            .iter()
            .filter(|p| services.capabilities.is_supported_path(p))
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
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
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
        let info = services.target_resolver.resolve(&current_path, &args);
        editor.icon_preview = services
            .icon
            .extract_icon(&info.icon_path)
            .and_then(to_render_image);
        if editor.name.read(cx).value().trim().is_empty() {
            let default_name = info.default_display_name();
            if !default_name.is_empty() {
                editor
                    .name
                    .update(cx, |input, cx| input.set_value(default_name, cx));
            }
        }
    }

    pub(crate) fn browse_executable(&mut self, cx: &mut Context<Self>) {
        let services = Arc::clone(&cx.global::<AppRuntime>().services);
        let exts: Vec<&str> = services
            .capabilities
            .supported_extensions
            .iter()
            .map(String::as_str)
            .collect();
        let picked = rfd::FileDialog::new()
            .add_filter("Applications and shortcuts (*.exe;*.lnk)", &exts)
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
                let default_name = services
                    .target_resolver
                    .resolve(&path_str, "")
                    .default_display_name();
                editor
                    .name
                    .update(cx, |input, cx| input.set_value(default_name, cx));
            }
            editor.last_preview_path.clear();
        }
        self.sync_editor_preview(cx);
        cx.notify();
    }

    pub(crate) fn save_editor(&mut self, cx: &mut Context<Self>) {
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
        self.save_profiles(cx);
        self.reload_icons(cx);
        self.open_next_dropped(cx);
        cx.notify();
    }

    pub(crate) fn cancel_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = ModalState::None;
        self.open_next_dropped(cx);
        cx.notify();
    }

    pub(crate) fn reorder_profile(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if self.running || !reorder_profiles(&mut self.profiles, from, to) {
            return;
        }
        if from < self.icons.len() && to <= self.icons.len() {
            let icon = self.icons.remove(from);
            self.icons.insert(to.min(self.icons.len()), icon);
        }
        self.icon_generation = self.icon_generation.wrapping_add(1);
        self.selected = Some(to);
        self.context_menu = None;
        self.save_profiles(cx);
        cx.notify();
    }

    pub(crate) fn confirm_delete(&mut self, cx: &mut Context<Self>) {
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
            self.save_profiles(cx);
        }
        self.modal = ModalState::None;
        cx.notify();
    }

    pub(crate) fn launch_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        let launched_at = match runtime::start_launch(selected_idx, profile, cx) {
            Ok(ts) => ts,
            Err(err) => {
                self.banner = Some((err, true));
                cx.notify();
                return;
            }
        };
        self.profiles[selected_idx].last_launched_at = Some(launched_at);
        self.banner = None;
        self.sync_from_runtime(cx);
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
