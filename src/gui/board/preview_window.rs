//! Hold-key inspection in a native window. The board owns its lifetime; the
//! preview owns content, scrolling and image geometry, and only requests closure.

mod image_viewport;

use std::{path::PathBuf, sync::Arc, time::Duration};

use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext, AsKeystroke, Bounds, Context, Entity,
    FocusHandle, KeyDownEvent, KeyUpEvent, ListAlignment, ListState, MouseButton, Pixels, Point,
    Render, SharedString, Size, StyledImage, Subscription, Task, WeakEntity, Window, WindowBounds,
    WindowKind, WindowOptions,
    base::TestSupportExt,
    component::{
        ActiveTheme, Disableable, IconName, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        scroll::Scrollbar,
        spinner::Spinner,
        status_bar::StatusBar,
    },
    div, img, list, point,
    popup::{PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupOptions},
    prelude::{
        FluentBuilder, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
        Styled,
    },
    px, size,
};
#[cfg(target_os = "linux")]
use raw_window_handle::RawWindowHandle;
use rust_i18n::t;

use super::{ActivePanel, RopyBoard, actions::PreviewSelection};
use crate::{
    repository::{ClipboardRecord, ContentType, deserialize_file_paths},
    utils::read_or_recover,
};
use image_viewport::ImageViewport;

#[derive(Default, PartialEq, Eq)]
pub(super) enum PreviewKeyState {
    #[default]
    Released,
    Held,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PreviewMode {
    Hold,
    Hover,
}

#[derive(Default)]
pub(super) struct HoverPreviewState {
    hovered_record_id: Option<u64>,
    anchor_y: Option<Pixels>,
    open_task: Option<Task<()>>,
    close_task: Option<Task<()>>,
    preview_hovered: bool,
}

impl HoverPreviewState {
    fn reset(&mut self) {
        self.hovered_record_id = None;
        self.anchor_y = None;
        self.open_task = None;
        self.close_task = None;
        self.preview_hovered = false;
    }
}

pub(super) struct PreviewSession {
    handle: AnyWindowHandle,
    parent: AnyWindowHandle,
    view: WeakEntity<PreviewWindow>,
    mode: PreviewMode,
    placement: PreviewPlacement,
    displayed_record_id: u64,
    _closed: Subscription,
    _owner_released: Subscription,
    focus_check: Option<Task<()>>,
}

const PREVIEW_GAP_PX: f32 = 10.0;
const PREVIEW_MIN_SIDE_WIDTH_PX: f32 = 240.0;
const PREVIEW_CHROME_HEIGHT_PX: f32 = 64.0;
const PREVIEW_TEXT_WIDTH_PX: f32 = 380.0;
const PREVIEW_TEXT_MIN_HEIGHT_PX: f32 = 220.0;
const PREVIEW_TEXT_MAX_HEIGHT_PX: f32 = 440.0;
const PREVIEW_FILE_WIDTH_PX: f32 = 420.0;
const PREVIEW_FILE_MIN_HEIGHT_PX: f32 = 200.0;
const PREVIEW_FILE_MAX_HEIGHT_PX: f32 = 380.0;
const PREVIEW_IMAGE_MIN_CANVAS_WIDTH_PX: f32 = 260.0;
const PREVIEW_IMAGE_MIN_CANVAS_HEIGHT_PX: f32 = 160.0;
const PREVIEW_IMAGE_MAX_CANVAS_WIDTH_PX: f32 = 500.0;
const PREVIEW_IMAGE_MAX_CANVAS_HEIGHT_PX: f32 = 420.0;
const PREVIEW_IMAGE_FALLBACK_WIDTH_PX: f32 = 380.0;
const PREVIEW_IMAGE_FALLBACK_HEIGHT_PX: f32 = 320.0;

fn preview_target_size(
    record: &ClipboardRecord,
    scale_factor: f32,
    dimensions: Option<(u32, u32)>,
) -> Size<Pixels> {
    match record.content_type {
        ContentType::Image => preview_image_window_size(dimensions, scale_factor),
        ContentType::FilePath => {
            let count = deserialize_file_paths(&record.content).len().max(1);
            #[expect(clippy::cast_precision_loss, reason = "file count fits UI geometry")]
            let height = (count as f32)
                .mul_add(20.0, 24.0 + PREVIEW_CHROME_HEIGHT_PX)
                .clamp(PREVIEW_FILE_MIN_HEIGHT_PX, PREVIEW_FILE_MAX_HEIGHT_PX);
            size(px(PREVIEW_FILE_WIDTH_PX), px(height))
        }
        ContentType::Text | ContentType::RichText => {
            let estimated_lines: usize = record
                .content
                .lines()
                .map(|line| (line.chars().count() / 45).max(1))
                .sum::<usize>()
                .clamp(1, 100);
            #[expect(
                clippy::cast_precision_loss,
                reason = "capped line count fits UI geometry"
            )]
            let height = (estimated_lines as f32)
                .mul_add(18.0, 24.0 + PREVIEW_CHROME_HEIGHT_PX)
                .clamp(PREVIEW_TEXT_MIN_HEIGHT_PX, PREVIEW_TEXT_MAX_HEIGHT_PX);
            size(px(PREVIEW_TEXT_WIDTH_PX), px(height))
        }
    }
}

fn preview_image_window_size(dimensions: Option<(u32, u32)>, scale_factor: f32) -> Size<Pixels> {
    let Some((width, height)) = dimensions.filter(|(w, h)| *w > 0 && *h > 0) else {
        return size(
            px(PREVIEW_IMAGE_FALLBACK_WIDTH_PX),
            px(PREVIEW_IMAGE_FALLBACK_HEIGHT_PX),
        );
    };
    let scale_factor = scale_factor.max(1.0);
    #[expect(
        clippy::cast_precision_loss,
        reason = "raster dimensions fit UI geometry"
    )]
    let (logical_w, logical_h) = (width as f32 / scale_factor, height as f32 / scale_factor);
    let fit_scale = (PREVIEW_IMAGE_MAX_CANVAS_WIDTH_PX / logical_w)
        .min(PREVIEW_IMAGE_MAX_CANVAS_HEIGHT_PX / logical_h)
        .min(1.0);
    let canvas_w = (logical_w * fit_scale).max(PREVIEW_IMAGE_MIN_CANVAS_WIDTH_PX);
    let canvas_h = (logical_h * fit_scale).max(PREVIEW_IMAGE_MIN_CANVAS_HEIGHT_PX);
    size(px(canvas_w), px(canvas_h + PREVIEW_CHROME_HEIGHT_PX))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SidePreference {
    Right,
    Left,
}

struct PreviewPlacement {
    bounds: Bounds<Pixels>,
    kind: WindowKind,
}

impl PreviewSession {
    fn update_content(
        &mut self,
        placement: PreviewPlacement,
        record_id: u64,
        content: Content,
        cx: &mut App,
    ) {
        let previous_size = self.placement.bounds.size;
        if self
            .handle
            .update(cx, |_, window, cx| {
                if previous_size != placement.bounds.size {
                    window.resize(placement.bounds.size);
                }
                let _ = self
                    .view
                    .update(cx, |preview, cx| preview.set_content(content, cx));
            })
            .is_ok()
        {
            self.placement = placement;
            self.displayed_record_id = record_id;
        }
    }
}

impl PreviewPlacement {
    fn requires_reopen(&self, current: &Self) -> bool {
        // GPUI can resize a mapped popup, but cannot update its anchor options.
        if self.kind != current.kind {
            return true;
        }
        if matches!(self.kind, WindowKind::AnchoredPopup(_)) {
            return false;
        }
        (self.bounds.origin.x - current.bounds.origin.x).abs() > px(0.5)
            || (self.bounds.origin.y - current.bounds.origin.y).abs() > px(0.5)
    }
}

#[cfg_attr(not(target_os = "linux"), expect(clippy::missing_const_for_fn))]
fn uses_wayland_popup(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    {
        // Inspect the actual backend, not the session environment: X11 and headless
        // windows can also run inside a Wayland session.
        matches!(
            raw_window_handle::HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()),
            Ok(RawWindowHandle::Wayland(_))
        )
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        false
    }
}

fn preview_placement(
    work_area: Bounds<Pixels>,
    parent_bounds: Bounds<Pixels>,
    desired_size: Size<Pixels>,
    anchor_y: Option<Pixels>,
    side_preference: SidePreference,
    parent: AnyWindowHandle,
    wayland: bool,
) -> PreviewPlacement {
    if !wayland {
        return PreviewPlacement {
            bounds: preview_bounds(
                work_area,
                parent_bounds,
                desired_size,
                anchor_y,
                side_preference,
            ),
            // Match the main popup's level; Floating is below it on macOS.
            kind: WindowKind::PopUp,
        };
    }

    // Preserve popup-edge docking. Convert the scroll-aware vertical anchor to
    // parent-local coordinates; Wayland toplevel screen origins are not available.
    let parent_size = parent_bounds.size;
    let y = (anchor_y.unwrap_or_else(|| parent_bounds.top()) - parent_bounds.top())
        .clamp(px(0.), (parent_size.height - px(1.)).max(px(0.)));
    let (anchor, gravity, offset_x) = match side_preference {
        SidePreference::Right => (
            PopupAnchor::TopRight,
            PopupGravity::BottomRight,
            px(PREVIEW_GAP_PX),
        ),
        SidePreference::Left => (
            PopupAnchor::TopLeft,
            PopupGravity::BottomLeft,
            px(-PREVIEW_GAP_PX),
        ),
    };
    PreviewPlacement {
        // Only the requested size is meaningful. The compositor fits and places it.
        bounds: Bounds::new(Point::default(), desired_size),
        kind: WindowKind::AnchoredPopup(PopupOptions {
            parent,
            anchor_rect: Bounds::new(
                point(px(0.), y),
                size(parent_size.width.max(px(1.)), px(1.)),
            ),
            anchor,
            gravity,
            constraint_adjustment: PopupConstraintAdjustment::all(),
            offset: point(offset_x, px(0.)),
            grab: false,
        }),
    }
}

fn preview_bounds(
    work_area: Bounds<Pixels>,
    parent_bounds: Bounds<Pixels>,
    desired_size: Size<Pixels>,
    anchor_y: Option<Pixels>,
    side_preference: SidePreference,
) -> Bounds<Pixels> {
    let gap = px(PREVIEW_GAP_PX);
    let desired_w = desired_size.width.min(work_area.size.width);
    let height = desired_size.height.min(work_area.size.height);
    let min_side_w = px(PREVIEW_MIN_SIDE_WIDTH_PX).min(desired_w);

    let right_space = (work_area.right() - parent_bounds.right() - gap).max(px(0.));
    let left_space = (parent_bounds.left() - work_area.left() - gap).max(px(0.));

    let (x, width) = match side_preference {
        SidePreference::Right => {
            if right_space >= desired_w {
                (parent_bounds.right() + gap, desired_w)
            } else if left_space >= desired_w {
                (parent_bounds.left() - gap - desired_w, desired_w)
            } else if right_space >= left_space && right_space >= min_side_w {
                (parent_bounds.right() + gap, right_space)
            } else if left_space >= min_side_w {
                (parent_bounds.left() - gap - left_space, left_space)
            } else {
                let ideal_x = parent_bounds.center().x - desired_w / 2.;
                let min_x = work_area.left();
                let max_x = (work_area.right() - desired_w).max(min_x);
                (ideal_x.clamp(min_x, max_x), desired_w)
            }
        }
        SidePreference::Left => {
            if left_space >= desired_w {
                (parent_bounds.left() - gap - desired_w, desired_w)
            } else if right_space >= desired_w {
                (parent_bounds.right() + gap, desired_w)
            } else if left_space >= right_space && left_space >= min_side_w {
                (parent_bounds.left() - gap - left_space, left_space)
            } else if right_space >= min_side_w {
                (parent_bounds.right() + gap, right_space)
            } else {
                let ideal_x = parent_bounds.center().x - desired_w / 2.;
                let min_x = work_area.left();
                let max_x = (work_area.right() - desired_w).max(min_x);
                (ideal_x.clamp(min_x, max_x), desired_w)
            }
        }
    };

    let min_y = work_area.top();
    let max_y = (work_area.bottom() - height).max(min_y);
    let y = anchor_y
        .unwrap_or_else(|| parent_bounds.top())
        .clamp(min_y, max_y);

    Bounds::new(point(x, y), size(width, height))
}

pub(super) fn is_preview_key(key: &str, cx: &App) -> bool {
    cx.key_bindings()
        .borrow()
        .bindings_for_action(&PreviewSelection)
        .any(|binding| {
            binding
                .keystrokes()
                .last()
                .is_some_and(|stroke| stroke.as_keystroke().key == key)
        })
}

const PREVIEW_HOVER_OPEN_DELAY: Duration = Duration::from_millis(350);
const PREVIEW_HOVER_GRID_SWITCH_DELAY: Duration = Duration::from_millis(250);
const PREVIEW_HOVER_CLOSE_DELAY: Duration = Duration::from_millis(200);

impl PreviewSession {
    fn new(
        handle: AnyWindowHandle,
        entity: &Entity<PreviewWindow>,
        parent: AnyWindowHandle,
        mode: PreviewMode,
        placement: PreviewPlacement,
        record_id: u64,
        cx: &Context<'_, RopyBoard>,
    ) -> Self {
        let owner = cx.weak_entity();
        let closed = cx.on_window_closed(move |cx, id| {
            if id == parent.window_id() || id == handle.window_id() {
                let owner = owner.clone();
                // Window removal can synchronously notify while the board
                // is still leased by close_preview.
                cx.defer(move |cx| {
                    let _ = owner.update(cx, |board, cx| {
                        if board
                            .preview_window
                            .as_ref()
                            .is_some_and(|session| session.handle == handle)
                        {
                            board.close_preview(cx);
                        }
                    });
                });
            }
        });
        let owner_released = cx.on_release(move |_, cx| {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        });
        Self {
            handle,
            parent,
            view: entity.downgrade(),
            mode,
            placement,
            displayed_record_id: record_id,
            _closed: closed,
            _owner_released: owner_released,
            focus_check: None,
        }
    }
}

impl RopyBoard {
    pub(super) fn is_hold_preview_active(&self) -> bool {
        self.preview_window
            .as_ref()
            .is_some_and(|session| session.mode == PreviewMode::Hold)
    }

    pub(super) fn is_hover_preview_active(&self) -> bool {
        self.preview_window
            .as_ref()
            .is_some_and(|session| session.mode == PreviewMode::Hover)
    }

    pub(super) fn cancel_hover_preview(&mut self, cx: &mut Context<'_, Self>) {
        self.hover_preview.reset();
        if self.is_hover_preview_active() {
            self.dismiss_preview(cx);
        }
    }

    pub(super) fn on_record_hover(
        &mut self,
        record_id: u64,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if hovered {
            if !self.settings_editor.panel_state.hover_preview_enabled
                || self.ui_state.any_overlay_visible()
                || window.has_active_dialog(cx)
                || self.active_panel != ActivePanel::ClipboardList
                || self.preview_key == PreviewKeyState::Held
                || self.is_hold_preview_active()
            {
                return;
            }
            self.hover_preview.close_task = None;
            self.hover_preview.hovered_record_id = Some(record_id);
            let parent_top = window.bounds().top();
            self.hover_preview.anchor_y =
                Some((parent_top + window.mouse_position().y - px(20.)).max(parent_top));

            if self.is_hover_preview_active() {
                if self.layout_mode == crate::config::LayoutMode::Grid {
                    self.hover_preview.open_task =
                        Some(cx.spawn_in(window, async move |this, cx| {
                            cx.background_executor()
                                .timer(PREVIEW_HOVER_GRID_SWITCH_DELAY)
                                .await;
                            let _ = this.update_in(cx, |board, window, cx| {
                                if board.hover_preview.hovered_record_id == Some(record_id)
                                    && board.is_hover_preview_active()
                                {
                                    board.update_hover_preview_record(record_id, window, cx);
                                }
                            });
                        }));
                } else {
                    self.hover_preview.open_task = None;
                    self.update_hover_preview_record(record_id, window, cx);
                }
                return;
            }

            self.hover_preview.open_task = Some(cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(PREVIEW_HOVER_OPEN_DELAY)
                    .await;
                let _ = this.update_in(cx, |board, window, cx| {
                    if board.hover_preview.hovered_record_id != Some(record_id)
                        || board.preview_window.is_some()
                        || !board.settings_editor.panel_state.hover_preview_enabled
                        || board.ui_state.any_overlay_visible()
                        || window.has_active_dialog(cx)
                        || board.active_panel != ActivePanel::ClipboardList
                        || !crate::gui::window::has_native_focus(window)
                    {
                        return;
                    }
                    let record = read_or_recover(&board.records)
                        .iter()
                        .find(|r| r.id == record_id)
                        .cloned();
                    if let Some(record) = record {
                        board.open_preview_for_record(record, PreviewMode::Hover, window, cx);
                    }
                });
            }));
        } else if self.hover_preview.hovered_record_id == Some(record_id) {
            self.hover_preview.hovered_record_id = None;
            self.hover_preview.open_task = None;
            if self.is_hover_preview_active() && !self.hover_preview.preview_hovered {
                self.schedule_hover_close(window, cx);
            }
        }
    }

    pub(super) fn on_preview_hover(
        &mut self,
        hovered: bool,
        window: &Window,
        cx: &Context<'_, Self>,
    ) {
        if !self.is_hover_preview_active() {
            return;
        }
        self.hover_preview.preview_hovered = hovered;
        if hovered {
            self.hover_preview.close_task = None;
        } else if self.hover_preview.hovered_record_id.is_none() {
            self.schedule_hover_close(window, cx);
        }
    }

    fn schedule_hover_close(&mut self, window: &Window, cx: &Context<'_, Self>) {
        self.hover_preview.close_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(PREVIEW_HOVER_CLOSE_DELAY)
                .await;
            let _ = this.update(cx, |board, cx| {
                if board.is_hover_preview_active()
                    && board.hover_preview.hovered_record_id.is_none()
                    && !board.hover_preview.preview_hovered
                {
                    board.dismiss_preview(cx);
                }
            });
        }));
    }

    fn filtered_index_for_record_id(&self, record_id: u64) -> Option<usize> {
        let records = read_or_recover(&self.records);
        self.filtered_record_indices
            .iter()
            .position(|&ix| records.get(ix).is_some_and(|r| r.id == record_id))
    }

    fn preview_anchor(
        &self,
        record_index: Option<usize>,
        fallback_y: Option<Pixels>,
        window: &Window,
    ) -> (Option<Pixels>, SidePreference) {
        let parent_top = window.bounds().top();
        let parent_bottom = window.bounds().bottom();
        match self.layout_mode {
            crate::config::LayoutMode::Grid => {
                let viewport = self.grid_scroll_handle.bounds();
                if viewport.size.height <= px(0.) {
                    return (fallback_y, SidePreference::Right);
                }
                let Some(ix) = record_index else {
                    return (fallback_y, SidePreference::Right);
                };
                let layout = self
                    .grid_layout
                    .layout(&self.filtered_record_indices, &self.records);
                let Some(card) = layout.bounds.get(ix) else {
                    return (fallback_y, SidePreference::Right);
                };
                let y =
                    (parent_top + viewport.top() + card.top() + self.grid_scroll_handle.offset().y)
                        .clamp(parent_top, parent_bottom);
                let side = if card.center().x < viewport.size.width / 2. {
                    SidePreference::Left
                } else {
                    SidePreference::Right
                };
                (Some(y), side)
            }
            crate::config::LayoutMode::List => {
                if fallback_y.is_some() {
                    return (fallback_y, SidePreference::Right);
                }
                let y = record_index
                    .and_then(|ix| self.list_state.bounds_for_item(ix))
                    .map(|bounds| (parent_top + bounds.top()).clamp(parent_top, parent_bottom));
                (y, SidePreference::Right)
            }
        }
    }

    fn update_hover_preview_record(
        &mut self,
        record_id: u64,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(session) = self.preview_window.as_ref() else {
            return;
        };
        if session.mode != PreviewMode::Hover || session.displayed_record_id == record_id {
            return;
        }
        let record = read_or_recover(&self.records)
            .iter()
            .find(|r| r.id == record_id)
            .cloned();
        if let Some(record) = record {
            self.open_preview_for_record(record, PreviewMode::Hover, window, cx);
        }
    }

    pub(super) fn open_preview(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.cancel_hover_preview(cx);
        if self.preview_key == PreviewKeyState::Held
            || self.preview_window.is_some()
            || !self.settings_editor.panel_state.space_preview_enabled
            || self.active_panel != ActivePanel::ClipboardList
            || window.has_active_dialog(cx)
            || !self.focus_handle.is_focused(window)
        {
            return;
        }
        let record = {
            let records = read_or_recover(&self.records);
            self.filtered_record_indices
                .get(self.selected_index)
                .and_then(|ix| records.get(*ix))
                .cloned()
        };
        let Some(record) = record else {
            return;
        };
        self.open_preview_for_record(record, PreviewMode::Hold, window, cx);
    }

    fn open_preview_for_record(
        &mut self,
        record: ClipboardRecord,
        mode: PreviewMode,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if record.content_type != ContentType::Image {
            self.show_prepared_preview(record, mode, None, window, cx);
            return;
        }
        let load = cx.background_spawn(async move {
            let dimensions = image::image_dimensions(&record.content).ok();
            (record, dimensions)
        });
        let task = cx.spawn_in(window, async move |board, cx| {
            let (record, dimensions) = load.await;
            let _ = board.update_in(cx, |board, window, cx| {
                let current = match mode {
                    PreviewMode::Hold => board.preview_key == PreviewKeyState::Held,
                    PreviewMode::Hover => board.hover_preview.hovered_record_id == Some(record.id),
                };
                if current
                    && board.active_panel == ActivePanel::ClipboardList
                    && !board.ui_state.any_overlay_visible()
                    && !window.has_active_dialog(cx)
                {
                    board.show_prepared_preview(record, mode, dimensions, window, cx);
                }
            });
        });
        match mode {
            PreviewMode::Hold => {
                self.preview_key = PreviewKeyState::Held;
                self.hold_preview_load = Some(task);
            }
            PreviewMode::Hover => self.hover_preview.open_task = Some(task),
        }
    }

    fn show_prepared_preview(
        &mut self,
        record: ClipboardRecord,
        mode: PreviewMode,
        dimensions: Option<(u32, u32)>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(display) = window.display(cx) else {
            return;
        };
        let parent = window.window_handle();
        let record_id = record.id;
        let desired_size = preview_target_size(&record, window.scale_factor(), dimensions);
        let (record_index, fallback_y) = match mode {
            PreviewMode::Hold => (Some(self.selected_index), None),
            PreviewMode::Hover => (
                self.filtered_index_for_record_id(record_id),
                self.hover_preview.anchor_y,
            ),
        };
        let (anchor_y, side_preference) = self.preview_anchor(record_index, fallback_y, window);
        let placement = preview_placement(
            display.visible_bounds(),
            window.bounds(),
            desired_size,
            anchor_y,
            side_preference,
            parent,
            uses_wayland_popup(window),
        );
        let content = PreviewWindow::build_content(record, dimensions);
        if let Some(session) = self.preview_window.as_mut() {
            if !placement.requires_reopen(&session.placement) {
                session.update_content(placement, record_id, content, cx);
                return;
            }
            self.remove_preview(false, cx);
        }
        if mode == PreviewMode::Hold {
            self.preview_key = PreviewKeyState::Held;
        }
        let request = std::rc::Rc::new(());
        self.preview_open_request = Some(request.clone());
        let preview_owner = cx.weak_entity();
        let opening = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(placement.bounds)),
                display_id: Some(display.id()),
                kind: placement.kind.clone(),
                titlebar: None,
                focus: false,
                is_movable: false,
                is_minimizable: false,
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| PreviewWindow::new(preview_owner, parent, mode, content, window, cx))
            },
        );
        // Do not drop the task on cancellation: the native surface may already
        // exist even when the open result has not reached the board yet.
        cx.spawn(async move |owner, cx| {
            let mut result = Some(opening.await);
            cx.update(|cx| {
                let _ = parent.update(cx, |_, window, cx| {
                    let _ = owner.update(cx, |board, cx| {
                        if board.accept_preview_open(&request, mode, record_id, window, cx)
                            && let Some(result) = result.take()
                        {
                            match result {
                                Ok((handle, entity)) => {
                                    if mode == PreviewMode::Hover {
                                        window.activate_window();
                                    }
                                    board.preview_window = Some(PreviewSession::new(
                                        handle, &entity, parent, mode, placement, record_id, cx,
                                    ));
                                    cx.notify();
                                }
                                Err(error) => {
                                    tracing::error!(%error, "failed to open preview");
                                    if mode == PreviewMode::Hold {
                                        window.push_notification(
                                            t!("preview_open_failed").to_string(),
                                            cx,
                                        );
                                    }
                                }
                            }
                        }
                    });
                });
                if let Some(Ok((handle, _))) = result {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                }
            });
        })
        .detach();
    }

    fn accept_preview_open(
        &mut self,
        request: &std::rc::Rc<()>,
        mode: PreviewMode,
        record_id: u64,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !self
            .preview_open_request
            .as_ref()
            .is_some_and(|pending| std::rc::Rc::ptr_eq(pending, request))
        {
            return false;
        }
        self.preview_open_request = None;
        let current = match mode {
            PreviewMode::Hold => self.preview_key == PreviewKeyState::Held,
            PreviewMode::Hover => self.hover_preview.hovered_record_id == Some(record_id),
        };
        current
            && self.active_panel == ActivePanel::ClipboardList
            && !self.ui_state.any_overlay_visible()
            && !window.has_active_dialog(cx)
    }

    pub(super) fn close_preview(&mut self, cx: &mut Context<'_, Self>) -> bool {
        let loading = self.hold_preview_load.take().is_some();
        let opening = self.preview_open_request.take().is_some();
        self.hover_preview.reset();
        self.remove_preview(true, cx) || loading || opening
    }

    pub(super) fn dismiss_preview(&mut self, cx: &mut Context<'_, Self>) {
        self.hold_preview_load = None;
        self.preview_open_request = None;
        self.hover_preview.reset();
        self.remove_preview(false, cx);
    }

    fn remove_preview(&mut self, restore_parent: bool, cx: &mut Context<'_, Self>) -> bool {
        let Some(session) = self.preview_window.take() else {
            return false;
        };
        if session.mode == PreviewMode::Hover {
            self.hover_preview.open_task = None;
            self.hover_preview.close_task = None;
            self.hover_preview.preview_hovered = false;
        }
        let restore_focus = session
            .handle
            .update(cx, |_, window, _| {
                let active = window.is_window_active();
                window.remove_window();
                restore_parent && active
            })
            .unwrap_or(false);
        if restore_focus {
            // Do not use popup activation: it resets search, selection and geometry.
            cx.defer(move |cx| {
                let _ = session
                    .parent
                    .update(cx, |_, window, _| window.activate_window());
            });
        }
        cx.notify();
        true
    }

    pub(super) fn defer_preview_focus_check(&mut self, window: &Window, cx: &Context<'_, Self>) {
        let Some(session) = self.preview_window.as_mut() else {
            return;
        };
        // Native main-window deactivation arrives before preview activation.
        // Allow the OS focus transition to settle; releasing the key still closes
        // immediately. Owning the task in the session cancels stale checks.
        session.focus_check = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(75))
                .await;
            let _ = this.update_in(cx, |board, window, cx| {
                let Some(session) = board.preview_window.as_ref() else {
                    return;
                };
                // On macOS App::active_window uses NSApplication.mainWindow,
                // which excludes popup panels even when they have keyboard focus.
                let preview_active = session
                    .handle
                    .update(cx, |_, preview, _| preview.is_window_active())
                    .unwrap_or(false);
                if preview_active || crate::gui::window::has_native_focus(window) {
                    return;
                }
                board.preview_key = PreviewKeyState::Released;
                board.close_preview(cx);
                board.cancel_shortcut_recording(cx);
                if Self::should_auto_hide_on_focus_out(board.pinned)
                    && !window.has_active_dialog(cx)
                {
                    board.invalidate_copy_confirmation();
                    board.clear_search(window, cx);
                    crate::gui::hide_window(window, cx, board.pinned);
                }
            });
        }));
    }
}

enum Content {
    Text {
        title: SharedString,
        details: SharedString,
        lines: Arc<Vec<SharedString>>,
        scroll: ListState,
    },
    Image {
        path: PathBuf,
        load: ImageLoad,
    },
}

#[derive(Clone, Copy)]
enum ImageLoad {
    Ready(Size<Pixels>),
    Failed,
}

struct PreviewWindow {
    owner: WeakEntity<RopyBoard>,
    parent: AnyWindowHandle,
    mode: PreviewMode,
    focus: FocusHandle,
    content: Content,
    image: ImageViewport,
    drag_origin: Option<(Point<Pixels>, Point<Pixels>)>,
    _activation: Subscription,
}

impl PreviewWindow {
    fn new(
        owner: WeakEntity<RopyBoard>,
        parent: AnyWindowHandle,
        mode: PreviewMode,
        content: Content,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        // Window-local focus does not activate the native window. Hover previews
        // need a keyboard dispatch path even when the first click is a toolbar button.
        window.focus(&focus, cx);
        window.set_window_title(&t!("preview_title"));
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                let owner = this.owner.clone();
                let parent = this.parent;
                cx.defer(move |cx| {
                    let _ = parent.update(cx, |_, window, cx| {
                        let _ = owner
                            .update(cx, |board, cx| board.defer_preview_focus_check(window, cx));
                    });
                });
            }
        });
        Self {
            owner,
            parent,
            mode,
            focus,
            content,
            image: ImageViewport::default(),
            drag_origin: None,
            _activation: activation,
        }
    }

    fn set_content(&mut self, content: Content, cx: &mut Context<'_, Self>) {
        self.content = content;
        self.image = ImageViewport::default();
        self.drag_origin = None;
        cx.notify();
    }

    fn build_content(record: ClipboardRecord, dimensions: Option<(u32, u32)>) -> Content {
        if record.content_type == ContentType::Image {
            #[expect(
                clippy::cast_precision_loss,
                reason = "raster dimensions fit UI geometry"
            )]
            let load = match dimensions {
                Some((width, height)) if width > 0 && height > 0 => {
                    ImageLoad::Ready(size(px(width as f32), px(height as f32)))
                }
                _ => ImageLoad::Failed,
            };
            Content::Image {
                path: PathBuf::from(record.content),
                load,
            }
        } else {
            let (text, title, details) = if record.content_type == ContentType::FilePath {
                let paths = deserialize_file_paths(&record.content);
                let details = t!("record_file_count", count = paths.len()).into_owned();
                (paths.join("\n"), t!("preview_files"), details)
            } else {
                let details =
                    t!("preview_characters", count = record.content.chars().count()).into_owned();
                (record.content, t!("preview_text"), details)
            };
            let lines: Vec<SharedString> = text
                .split('\n')
                .map(|line| {
                    if line.is_empty() {
                        SharedString::from(" ")
                    } else {
                        SharedString::from(line.to_owned())
                    }
                })
                .collect();
            let scroll = ListState::new(lines.len(), ListAlignment::Top, px(200.));
            Content::Text {
                title: title.into_owned().into(),
                details: details.into(),
                lines: Arc::new(lines),
                scroll,
            }
        }
    }

    fn request_close(&self, window: &Window, cx: &mut Context<'_, Self>) {
        let owner = self.owner.clone();
        let handle = window.window_handle();
        cx.defer(move |cx| {
            let _ = owner.update(cx, |board, cx| {
                // A delayed callback from a previous preview must not close a new one.
                if board
                    .preview_window
                    .as_ref()
                    .is_some_and(|session| session.handle == handle)
                {
                    board.close_preview(cx);
                }
            });
        });
    }

    fn render_content(&self, cx: &Context<'_, Self>) -> AnyElement {
        match &self.content {
            Content::Text { lines, scroll, .. } => {
                let lines = lines.clone();
                div()
                    .id("preview-text")
                    .test_support()
                    .relative()
                    .size_full()
                    .child(
                        list(scroll.clone(), move |ix, _, _| {
                            div()
                                .id(("preview-line", ix))
                                .test_support()
                                .aria_label(lines[ix].clone())
                                .px_4()
                                .when(ix == 0, Styled::pt_3)
                                .when(ix + 1 == lines.len(), Styled::pb_3)
                                .min_w_0()
                                .text_xs()
                                .line_height(gpui_kit::relative(1.45))
                                .child(lines[ix].clone())
                                .into_any_element()
                        })
                        .size_full(),
                    )
                    .child(Scrollbar::vertical(scroll))
                    .into_any_element()
            }
            Content::Image { path, load } => {
                let source = path.clone();
                let load = *load;
                // Canvas uses resolved geometry so header/font scaling and resizing
                // cannot desynchronize pointer coordinates from raster placement.
                gpui_kit::canvas(
                    cx.processor(move |this, bounds, window, cx| {
                        let previous_scale = this.image.scale();
                        this.image.set_bounds(bounds);
                        let child = if let ImageLoad::Ready(dimensions) = load {
                            // Original size means one raster pixel per display pixel,
                            // including Retina/HiDPI windows.
                            this.image.set_dimensions(
                                dimensions.map(|edge| edge / window.scale_factor()),
                            );
                            // The first layout and native resizes resolve the fit scale here.
                            // Refresh the footer only when that resolved scale changes.
                            if (this.image.scale() - previous_scale).abs() > f32::EPSILON {
                                window.request_animation_frame();
                            }
                            let placement = this.image.placement();
                            div()
                                .size_full()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .id("preview-image")
                                        .test_support()
                                        .absolute()
                                        .left(placement.origin.x)
                                        .top(placement.origin.y)
                                        .w(placement.size.width)
                                        .h(placement.size.height)
                                        .child(
                                            img(source.clone())
                                                .size_full()
                                                .with_loading(|| Spinner::new().into_any_element())
                                                .with_fallback(|| {
                                                    div()
                                                        .child(
                                                            t!("preview_unavailable").to_string(),
                                                        )
                                                        .into_any_element()
                                                }),
                                        ),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .child(t!("preview_unavailable").to_string())
                                .into_any_element()
                        };
                        let mut child = child;
                        child.layout_as_root(
                            bounds.size.map(gpui_kit::AvailableSpace::Definite),
                            window,
                            cx,
                        );
                        child.prepaint_at(bounds.origin, window, cx);
                        child
                    }),
                    |_, mut child, window, cx| child.paint(window, cx),
                )
                .size_full()
                .into_any_element()
            }
        }
    }
}

impl PreviewWindow {
    fn render_header(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let (title, details): (SharedString, SharedString) = match &self.content {
            Content::Text { title, details, .. } => (title.clone(), details.clone()),
            Content::Image { load, .. } => {
                let details = match load {
                    ImageLoad::Ready(dimensions) => t!(
                        "preview_dimensions",
                        width = format!("{:.0}", f32::from(dimensions.width)),
                        height = format!("{:.0}", f32::from(dimensions.height))
                    )
                    .into_owned(),
                    ImageLoad::Failed => String::new(),
                };
                (t!("preview_image").into_owned().into(), details.into())
            }
        };
        div()
            .id("preview-header")
            .test_support()
            .flex()
            .items_center()
            .flex_shrink_0()
            .h_8()
            .px_3()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .text_xs()
            .child(div().font_weight(gpui_kit::FontWeight::MEDIUM).child(title))
            .child(
                div()
                    .id("preview-details")
                    .test_support()
                    .aria_label(details.clone())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(details),
            )
            .child(
                Button::new("preview-close")
                    .small()
                    .ghost()
                    .icon(IconName::Close)
                    .accessibility_label(t!("preview_close"))
                    .tooltip(t!("preview_close"))
                    .on_click(cx.listener(|this, _, window, cx| this.request_close(window, cx))),
            )
    }

    fn render_footer(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let image_content = matches!(self.content, Content::Image { .. });
        let image_ready = matches!(
            self.content,
            Content::Image {
                load: ImageLoad::Ready(_),
                ..
            }
        );
        let scale = t!(
            "preview_scale",
            percent = format!("{:.0}", self.image.scale() * 100.)
        )
        .into_owned();
        let release_hint =
            (self.mode == PreviewMode::Hold).then(|| t!("preview_release_to_close").into_owned());
        div()
            .id("preview-footer")
            .test_support()
            .flex_shrink_0()
            .child(
                StatusBar::new()
                    .w_full()
                    .when_some(release_hint, |bar, hint| {
                        bar.left(div().truncate().child(hint))
                    })
                    .when(image_ready, |bar| {
                        bar.right(
                            div()
                                .id("preview-scale")
                                .test_support()
                                .aria_label(scale.clone())
                                .child(scale),
                        )
                    })
                    .when(image_content, |bar| {
                        bar.right(
                            Button::new("preview-fit")
                                .small()
                                .ghost()
                                .label(t!("preview_fit"))
                                .disabled(!image_ready)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.image.reset();
                                    cx.notify();
                                })),
                        )
                        .right(
                            Button::new("preview-original")
                                .small()
                                .ghost()
                                .label(t!("preview_actual_size"))
                                .accessibility_label(t!("preview_original"))
                                .tooltip(t!("preview_original"))
                                .disabled(!image_ready)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.image.original_size();
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }
}

impl Render for PreviewWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let image_content = matches!(self.content, Content::Image { .. });
        div()
            .id("preview-root")
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .track_focus(&self.focus)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                let owner = this.owner.clone();
                let parent = this.parent;
                let hovered = *hovered;
                cx.defer(move |cx| {
                    let _ = parent.update(cx, |_, window, cx| {
                        let _ = owner.update(cx, |board, cx| {
                            board.on_preview_hover(hovered, window, cx);
                        });
                    });
                });
            }))
            .capture_key_up(cx.listener(|this, event: &KeyUpEvent, window, cx| {
                if is_preview_key(&event.keystroke.key, cx) {
                    let owner = this.owner.clone();
                    cx.defer(move |cx| {
                        let _ = owner
                            .update(cx, |board, _| board.preview_key = PreviewKeyState::Released);
                    });
                    this.request_close(window, cx);
                }
            }))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.request_close(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(self.render_header(cx))
            .child(
                div()
                    .id("preview-canvas")
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(image_content, |canvas| {
                        canvas
                            .bg(cx.theme().muted)
                            .on_scroll(cx.listener(
                                |this, event: &gpui_kit::ScrollEvent, window, cx| {
                                    this.image.zoom_at(
                                        event.position,
                                        f32::from(event.delta.pixel_delta(window.rem_size()).y),
                                    );
                                    cx.stop_propagation();
                                    cx.notify();
                                },
                            ))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, _| {
                                    this.drag_origin = Some((event.position, this.image.offset()));
                                }),
                            )
                            .on_mouse_move(cx.listener(
                                |this, event: &gpui_kit::MouseMoveEvent, _, cx| {
                                    if event.pressed_button == Some(MouseButton::Left) {
                                        if let Some((origin, offset)) = this.drag_origin {
                                            this.image.pan(offset + event.position - origin);
                                            cx.notify();
                                        }
                                    } else {
                                        this.drag_origin = None;
                                    }
                                },
                            ))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _, _| this.drag_origin = None),
                            )
                    })
                    .child(self.render_content(cx)),
            )
            .child(self.render_footer(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn test_preview_placement_wayland_uses_parent_edges_and_compositor_constraints(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.add_empty_window();
        let parent = cx.update(|cx| cx.windows()[0]);
        let parent_bounds = Bounds::new(point(px(900.), px(500.)), size(px(400.), px(550.)));
        let work_area = Bounds::new(point(px(800.), px(400.)), size(px(500.), px(600.)));
        let desired = size(px(500.), px(484.));
        for (side, anchor, gravity, offset_x) in [
            (
                SidePreference::Right,
                PopupAnchor::TopRight,
                PopupGravity::BottomRight,
                px(10.),
            ),
            (
                SidePreference::Left,
                PopupAnchor::TopLeft,
                PopupGravity::BottomLeft,
                px(-10.),
            ),
        ] {
            let placement = preview_placement(
                work_area,
                parent_bounds,
                desired,
                Some(px(740.)),
                side,
                parent,
                true,
            );
            assert_eq!(
                placement.bounds,
                Bounds::new(point(px(0.), px(0.)), desired)
            );
            let WindowKind::AnchoredPopup(options) = placement.kind else {
                unreachable!("Wayland preview must not create a managed toplevel");
            };
            assert_eq!(options.parent, parent);
            assert_eq!(
                options.anchor_rect,
                Bounds::new(point(px(0.), px(240.)), size(px(400.), px(1.)))
            );
            assert_eq!(options.anchor, anchor);
            assert_eq!(options.gravity, gravity);
            assert_eq!(options.offset, point(offset_x, px(0.)));
            assert_eq!(
                options.constraint_adjustment,
                PopupConstraintAdjustment::all()
            );
            assert!(!options.grab);
        }
        for (anchor_y, expected_y) in [(None, 0.), (Some(px(450.)), 0.), (Some(px(1100.)), 549.)] {
            let placement = preview_placement(
                work_area,
                parent_bounds,
                desired,
                anchor_y,
                SidePreference::Right,
                parent,
                true,
            );
            let WindowKind::AnchoredPopup(options) = placement.kind else {
                unreachable!()
            };
            assert_eq!(options.anchor_rect.top(), px(expected_y));
            assert!(options.anchor_rect.bottom() <= parent_bounds.size.height);
        }
    }

    #[gpui_kit::test]
    fn test_preview_placement_recreates_for_anchor_but_not_size_changes(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.add_empty_window();
        let parent = cx.update(|cx| cx.windows()[0]);
        let work_area = Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.)));
        let parent_bounds = Bounds::new(point(px(520.), px(120.)), size(px(400.), px(550.)));
        let desired = size(px(380.), px(320.));
        for wayland in [true, false] {
            let current = preview_placement(
                work_area,
                parent_bounds,
                desired,
                Some(px(200.)),
                SidePreference::Right,
                parent,
                wayland,
            );
            let resized = preview_placement(
                work_area,
                parent_bounds,
                size(px(420.), px(380.)),
                Some(px(200.)),
                SidePreference::Right,
                parent,
                wayland,
            );
            assert!(!resized.requires_reopen(&current));
            let moved = preview_placement(
                work_area,
                parent_bounds,
                desired,
                Some(px(240.)),
                SidePreference::Right,
                parent,
                wayland,
            );
            assert!(moved.requires_reopen(&current));
            let flipped = preview_placement(
                work_area,
                parent_bounds,
                desired,
                Some(px(200.)),
                SidePreference::Left,
                parent,
                wayland,
            );
            assert!(flipped.requires_reopen(&current));
            if !wayland {
                assert_eq!(current.kind, WindowKind::PopUp);
                assert_eq!(current.bounds.origin, point(px(930.), px(200.)));
            }
        }
    }

    #[test]
    fn test_preview_bounds_prefers_right_side_without_overlap() {
        let work_area = Bounds::new(point(px(0.), px(25.)), size(px(1440.), px(875.)));
        let parent = Bounds::new(point(px(200.), px(120.)), size(px(400.), px(550.)));
        let desired = size(px(380.), px(320.));

        let bounds = preview_bounds(work_area, parent, desired, None, SidePreference::Right);
        assert_eq!(bounds.origin, point(px(610.), px(120.)));
        assert_eq!(bounds.size, desired);
    }

    #[test]
    fn test_preview_bounds_flips_to_left_when_right_space_insufficient() {
        let work_area = Bounds::new(point(px(0.), px(25.)), size(px(1440.), px(875.)));
        let parent = Bounds::new(point(px(950.), px(120.)), size(px(400.), px(550.)));
        let desired = size(px(380.), px(320.));

        let bounds = preview_bounds(work_area, parent, desired, None, SidePreference::Right);
        assert_eq!(bounds.origin, point(px(560.), px(120.)));
        assert_eq!(bounds.size, desired);
    }

    #[test]
    fn test_preview_bounds_prefers_left_when_requested_and_falls_back_to_right() {
        let work_area = Bounds::new(point(px(0.), px(25.)), size(px(1440.), px(875.)));
        let centered_parent = Bounds::new(point(px(520.), px(120.)), size(px(400.), px(550.)));
        let desired = size(px(380.), px(320.));
        assert_eq!(
            preview_bounds(
                work_area,
                centered_parent,
                desired,
                None,
                SidePreference::Left
            )
            .origin,
            point(px(130.), px(120.))
        );

        let left_edge_parent = Bounds::new(point(px(40.), px(120.)), size(px(400.), px(550.)));
        assert_eq!(
            preview_bounds(
                work_area,
                left_edge_parent,
                desired,
                None,
                SidePreference::Left
            )
            .origin,
            point(px(450.), px(120.))
        );
    }

    #[test]
    fn test_preview_bounds_shrinks_width_to_fit_wider_side_and_clamps_vertical() {
        let work_area = Bounds::new(point(px(0.), px(25.)), size(px(1000.), px(600.)));
        let parent = Bounds::new(point(px(550.), px(400.)), size(px(400.), px(550.)));
        let desired = size(px(600.), px(400.));

        let bounds = preview_bounds(work_area, parent, desired, None, SidePreference::Right);
        assert_eq!(bounds.origin, point(px(0.), px(225.)));
        assert_eq!(bounds.size, size(px(540.), px(400.)));
    }

    #[test]
    fn test_preview_bounds_falls_back_to_overlay_when_neither_side_has_min_width() {
        let work_area = Bounds::new(point(px(0.), px(25.)), size(px(600.), px(600.)));
        let parent = Bounds::new(point(px(100.), px(50.)), size(px(400.), px(550.)));
        let desired = size(px(380.), px(320.));

        let bounds = preview_bounds(work_area, parent, desired, None, SidePreference::Right);
        assert_eq!(bounds.origin, point(px(110.), px(50.)));
        assert_eq!(bounds.size, desired);
    }

    #[test]
    fn test_preview_image_window_size_adapts_to_aspect_ratio_and_clamps() {
        // Wide 2:1 image at 1x scale fits max canvas 500x420 -> 500x250 canvas + 64 chrome.
        assert_eq!(
            preview_image_window_size(Some((1200, 600)), 1.0),
            size(px(500.), px(314.))
        );
        // Tiny icon respects minimum canvas 260x160 -> 260x224.
        assert_eq!(
            preview_image_window_size(Some((64, 64)), 2.0),
            size(px(260.), px(224.))
        );
        // Missing dimensions use fallback.
        assert_eq!(
            preview_image_window_size(None, 1.0),
            size(
                px(PREVIEW_IMAGE_FALLBACK_WIDTH_PX),
                px(PREVIEW_IMAGE_FALLBACK_HEIGHT_PX)
            )
        );
    }
}
