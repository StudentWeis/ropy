//! Popup lifetime and native visibility/focus control.
//!
//! One board outlives the native Wayland popup windows. Other platforms keep a
//! resident window; its X11 connection lives for the process lifetime.
//! Win32 handles below are borrowed from a live GPUI window for each call.

use std::cfg_select;

use gpui_kit::{
    App, AppContext, AsyncApp, Context, Entity, Global, Window, WindowHandle, component::Root,
};
#[cfg(any(target_os = "linux", target_os = "windows"))]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SW_HIDE, SW_RESTORE, SetForegroundWindow, SetWindowPos, ShowWindow,
};
#[cfg(target_os = "linux")]
use {super::x11::X11, std::sync::OnceLock};

#[cfg(target_os = "linux")]
static X11_INSTANCE: OnceLock<X11> = OnceLock::new();

/// On X11, query the server rather than trusting GPUI's cached active flag:
/// keyboard grabs can report deactivation, while pointer focus notifications
/// can report activation after the popup has already been hidden.
pub(crate) fn has_native_focus(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    if let Some(x11) = X11_INSTANCE.get() {
        return x11.has_input_focus().unwrap_or_else(|error| {
            tracing::warn!(%error, "failed to query X11 input focus");
            false
        });
    }
    window.is_window_active()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PopupLifetime {
    Resident,
    Transient,
}

type WindowAction = Box<dyn FnOnce(WindowHandle<Root>, &mut App)>;

struct Popup {
    handle: Option<WindowHandle<Root>>,
    board: Entity<super::board::RopyBoard>,
    opening: Option<Vec<WindowAction>>,
    lifetime: PopupLifetime,
    #[cfg(target_os = "linux")]
    activation: Option<crate::linux::activation::Activation>,
}

impl Global for Popup {}

impl Popup {
    fn install(
        handle: WindowHandle<Root>,
        lifetime: PopupLifetime,
        show_on_start: bool,
        cx: &mut App,
    ) {
        let Some(board) = handle.read(cx).ok().and_then(|root| {
            root.view()
                .clone()
                .downcast::<super::board::RopyBoard>()
                .ok()
        }) else {
            tracing::error!("failed to retain popup state");
            return;
        };
        cx.set_global(Self {
            handle: Some(handle),
            board,
            opening: None,
            lifetime,
            #[cfg(target_os = "linux")]
            activation: None,
        });
        if lifetime == PopupLifetime::Transient {
            cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
            // GPUI applies a one-shot startup token to the first surface. Keep
            // that surface when --show requested a visible first launch.
            if !show_on_start {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        }
    }
}

/// Retain the board independently of a native window. GPUI's Wayland backend
/// does not hide/remap a surface, so dismissal closes that window instead.
pub(crate) fn install(
    handle: WindowHandle<Root>,
    platform: &std::rc::Rc<dyn gpui_kit::Platform>,
    show_on_start: bool,
    cx: &mut App,
) {
    #[cfg(not(target_os = "linux"))]
    let _ = platform;
    #[cfg(target_os = "linux")]
    let activation = if crate::linux::is_wayland() {
        handle
            .update(cx, |_, window, _| {
                crate::linux::activation::Activation::new(window, platform.clone())
            })
            .ok()
            .and_then(|result| {
                result
                    .map_err(|error| tracing::warn!(%error, "Wayland activation unavailable"))
                    .ok()
            })
    } else {
        None
    };
    let lifetime = cfg_select! {
        target_os = "linux" => {
            if crate::linux::is_wayland() {
                PopupLifetime::Transient
            } else {
                PopupLifetime::Resident
            }
        }
        _ => PopupLifetime::Resident,
    };
    Popup::install(handle, lifetime, show_on_start, cx);
    #[cfg(target_os = "linux")]
    if cx.has_global::<Popup>() {
        cx.global_mut::<Popup>().activation = activation;
    }
}

pub(crate) fn board(cx: &App) -> Option<Entity<super::board::RopyBoard>> {
    cx.try_global::<Popup>().map(|popup| popup.board.clone())
}

fn window_handle(cx: &App) -> Option<WindowHandle<Root>> {
    let handle = cx.try_global::<Popup>()?.handle?;
    handle.read(cx).is_ok().then_some(handle)
}

/// Reuse the existing popup or queue an action behind the one pending open.
pub(crate) fn with_window(
    cx: &mut App,
    action: impl FnOnce(WindowHandle<Root>, &mut App) + 'static,
) {
    if let Some(handle) = window_handle(cx) {
        action(handle, cx);
        return;
    }
    if !cx.has_global::<Popup>() {
        return;
    }
    let popup = cx.global_mut::<Popup>();
    if let Some(actions) = &mut popup.opening {
        actions.push(Box::new(action));
        return;
    }
    popup.opening = Some(vec![Box::new(action)]);
    let board = popup.board.clone();
    let opening = super::app::reopen_window(cx, board);
    cx.spawn(async move |cx| {
        let result = opening.await;
        cx.update(|cx| {
            let popup = cx.global_mut::<Popup>();
            let actions = popup.opening.take().unwrap_or_default();
            match result {
                Ok(handle) => {
                    popup.handle = Some(handle);
                    for action in actions {
                        action(handle, cx);
                    }
                }
                Err(error) => tracing::error!(%error, "failed to reopen popup"),
            }
        });
    })
    .detach();
}

#[cfg(any(test, not(target_os = "linux")))]
pub(crate) fn show(cx: &mut App) {
    show_with_token(None, cx);
}

pub(crate) fn show_with_token(token: Option<&str>, cx: &mut App) {
    let token = token.map(str::to_owned);
    with_window(cx, move |handle, cx| {
        #[cfg(not(target_os = "linux"))]
        let _ = token;
        let _ = cx.update_window(handle.into(), |_, window, cx| {
            if let Some(board) = board(cx) {
                board.update(cx, |board, cx| {
                    board.on_active_action(&super::board::Active, window, cx);
                });
            }
            #[cfg(target_os = "linux")]
            if let Some(token) = token.as_deref()
                && crate::linux::is_wayland()
                && let Some(activation) = cx.global::<Popup>().activation.as_ref()
                && let Err(error) = activation.activate(window, token)
            {
                tracing::warn!(%error, "failed to apply Wayland activation token");
            }
        });
    });
}

/// Install native control before accepting activation requests.
///
/// # Errors
/// Returns an error when the native handle or X11 connection is unavailable.
#[cfg(target_os = "linux")]
pub(crate) fn initialize(window: &Window) -> Result<(), Box<dyn std::error::Error>> {
    let handle = HasWindowHandle::window_handle(window)?;
    let id = match handle.as_raw() {
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        RawWindowHandle::Xlib(handle) => u32::try_from(handle.window)?,
        _ => return Ok(()),
    };
    let x11 = X11::new(id)?;
    x11.hide_window()?;
    let _ = X11_INSTANCE.set(x11);
    Ok(())
}

/// Toggle only for the global shortcut; tray and OS activation remain show-only.
/// An unfocused pinned popup is brought forward instead of being dismissed.
pub(crate) fn activate_from_hotkey(cx: &AsyncApp, token: Option<&str>) {
    cx.update(|cx| {
        let handle = cx.try_global::<Popup>().and_then(|popup| popup.handle);
        let handled = handle.is_some_and(|handle| {
            cx.update_window(handle.into(), |_, window, cx| {
                if !has_native_focus(window) {
                    return false;
                }
                if let Some(board) = board(cx) {
                    board.update(cx, |board, cx| {
                        board.dismiss_from_hotkey(window, cx);
                    });
                }
                true
            })
            .unwrap_or(false)
        });
        if !handled {
            show_with_token(token, cx);
        }
    });
}

/// Dismiss the active popup. Wayland destroys the native window; resident
/// backends hide it through their platform API.
pub(crate) fn hide_window<T>(window: &mut Window, cx: &Context<'_, T>, pinned: bool) {
    if pinned {
        return;
    }
    if cx
        .try_global::<Popup>()
        .is_some_and(|popup| popup.lifetime == PopupLifetime::Transient)
    {
        window.remove_window();
        return;
    }
    cfg_select! {
        target_os = "macos" => {
            cx.hide();
        }
        target_os = "windows" => {
            if let Ok(window_handle) = HasWindowHandle::window_handle(window)
                && let RawWindowHandle::Win32(win32_handle) = window_handle.as_raw()
            {
                let hwnd = win32_handle.hwnd.get() as *mut std::ffi::c_void;
                // SAFETY: see module-level note. `SW_HIDE` only toggles visibility.
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
        }
        target_os = "linux" => {
            if let Some(x11) = X11_INSTANCE.get()
                && let Err(e) = x11.hide_window()
            {
                tracing::warn!(error = %e, "failed to hide window");
            }
        }
        _ => {}
    }
}

/// Restore the window and pull it to the foreground, mirroring the user's
/// expectation that activating from the tray / hotkey gives focus.
///
/// `window.activate_window()` is called unconditionally so that a window
/// created hidden (`WindowOptions::show = false`) is also brought on-screen
/// the first time the user triggers the hotkey or the tray "Show" entry —
/// on macOS this maps to `[NSWindow makeKeyAndOrderFront]`, which both
/// orders the window front and gives it key status.
pub(crate) fn active_window<T>(window: &mut Window, cx: &Context<'_, T>) {
    super::reset_window_geometry_for_activation(window, super::constants::default_window_size());
    window.activate_window();

    cfg_select! {
        target_os = "macos" => {
            cx.activate(true);
        }
        target_os = "windows" => {
            if let Ok(window_handle) = HasWindowHandle::window_handle(window)
                && let RawWindowHandle::Win32(win32_handle) = window_handle.as_raw()
            {
                let hwnd = win32_handle.hwnd.get() as *mut std::ffi::c_void;
                // SAFETY: see module-level note. Both calls only affect
                // visibility / focus.
                unsafe {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
            }
        }
        target_os = "linux" => {
            if let Some(x11) = X11_INSTANCE.get()
                && let Err(e) = x11.display_and_activate_window()
            {
                tracing::warn!(error = %e, "failed to activate window");
            }
        }
        _ => {}
    }
    #[cfg(target_os = "linux")]
    if cx.has_global::<crate::linux::hyprland::PopupRules>() {
        cx.background_executor()
            .spawn(async {
                crate::linux::hyprland::focus_popup();
            })
            .detach();
    }
}

/// Toggle the always-on-top Z-order on platforms that expose it
/// (macOS uses the `AppKit` equivalent at the GPUI level instead).
#[cfg_attr(target_os = "linux", expect(unused_variables))]
#[cfg(not(target_os = "macos"))]
pub fn set_always_on_top(window: &Window, pinned: bool) {
    #[cfg(target_os = "windows")]
    if let Ok(window_handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(win32_handle) = window_handle.as_raw()
    {
        let hwnd = win32_handle.hwnd.get() as *mut std::ffi::c_void;
        // SAFETY: see module-level note. `SWP_NOMOVE | SWP_NOSIZE` keeps
        // geometry untouched, so this only flips Z-order.
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE,
            };
            let hwnd_insert_after: *mut std::ffi::c_void =
                if pinned { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(hwnd, hwnd_insert_after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
    }

    #[cfg(target_os = "linux")]
    if let Some(x11) = X11_INSTANCE.get()
        && let Err(e) = x11.set_always_on_top(pinned)
    {
        tracing::warn!(error = %e, "failed to set always on top");
    }
}

#[cfg(test)]
#[expect(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use std::{
        assert_matches,
        sync::{Arc, Mutex, RwLock},
    };

    use gpui_kit::{TestAppContext, component::WindowExt, test::TestWindowExt};

    use super::*;
    use crate::{
        clipboard::CopyTracker,
        config::Settings,
        gui::{
            board::{bind_application_keys, filtering::ClearConfirmAction},
            repository::GlobalRepository,
            settings::GlobalSettings,
        },
        repository::ClipboardRecord,
        updater::models::UpdateStatus,
    };

    fn install_hidden_test_popup(cx: &TestAppContext) {
        let (copy_tx, _copy_rx) = async_channel::unbounded();
        let handle = crate::gui::app::wait_for_test_window(cx, |cx| {
            gpui_kit::init(cx);
            cx.set_global(GlobalSettings::new(Settings::default()));
            cx.set_global(GlobalRepository::new(None));
            bind_application_keys(cx);
            crate::gui::create_window(
                cx,
                Arc::new(RwLock::new(Vec::new())),
                Arc::new(Mutex::new(CopyTracker::default())),
                copy_tx,
            )
        })
        .unwrap();
        cx.update(|cx| {
            Popup::install(handle, PopupLifetime::Transient, false, cx);
        });
    }

    #[gpui_kit::test]
    fn test_hotkey_toggles_focused_popup_and_tray_only_shows(cx: &mut TestAppContext) {
        install_hidden_test_popup(cx);
        for pinned in [false, true] {
            activate_from_hotkey(&cx.to_async(), None);
            cx.run_until_parked();
            let handle = cx.update(|cx| {
                assert_eq!(cx.windows().len(), 1);
                show(cx);
                show(cx);
                assert_eq!(cx.windows().len(), 1, "show must never toggle");
                window_handle(cx).unwrap()
            });
            cx.update_window(handle.into(), |_, window, cx| {
                assert!(window.is_window_active());
                board(cx).unwrap().update(cx, |board, _| {
                    board.set_window_pinned(window, pinned);
                    assert_eq!(board.pinned, pinned);
                });
                window.render_frame(cx);
                window.press("/", cx);
                window.input("search marker", cx);
                window.render_frame(cx);
            })
            .unwrap();
            cx.run_until_parked();
            activate_from_hotkey(&cx.to_async(), None);
            cx.run_until_parked();
            cx.update(|cx| {
                assert!(
                    cx.windows().is_empty(),
                    "hotkey must dismiss even from search"
                );
                let board = board(cx).unwrap();
                assert!(!board.read(cx).pinned);
                assert!(board.read(cx).search_input.read(cx).value().is_empty());
            });
        }
    }

    #[gpui_kit::test]
    fn test_concurrent_popup_requests_share_one_reopened_window(cx: &TestAppContext) {
        install_hidden_test_popup(cx);
        cx.update(|cx| {
            assert_eq!(cx.windows().len(), 0);
            show(cx);
            show(cx);
            crate::gui::tray::send_open_settings(cx);
        });
        cx.run_until_parked();
        cx.read(|cx| {
            assert_eq!(cx.windows().len(), 1);
            let retained = board(cx).unwrap();
            assert_matches!(
                retained.read(cx).active_panel,
                crate::gui::board::ActivePanel::Settings
            );
        });
    }

    #[gpui_kit::test]
    fn test_popup_reactivation_preserves_dialog_focus_and_panel(cx: &mut TestAppContext) {
        install_hidden_test_popup(cx);
        activate_from_hotkey(&cx.to_async(), None);
        cx.run_until_parked();
        let handle = cx.update(|cx| window_handle(cx).unwrap());
        cx.update_window(handle.into(), |_, window, cx| {
            board(cx).unwrap().update(cx, |board, cx| {
                board.set_window_pinned(window, true);
                board.open_clear_confirm(ClearConfirmAction::AllHistory, window, cx);
            });
            window.render_frame(cx);
        })
        .unwrap();
        // The dialog defers focus to its first tab stop after its first frame.
        cx.run_until_parked();
        let dialog_focus = cx
            .update_window(handle.into(), |_, window, cx| {
                window.focused(cx).expect("clear dialog focus")
            })
            .unwrap();
        gpui_kit::VisualTestContext::from_window(handle.into(), cx).deactivate_window();
        activate_from_hotkey(&cx.to_async(), None);
        cx.run_until_parked();
        cx.update(crate::gui::tray::send_open_settings);
        cx.update_window(handle.into(), |_, window, cx| {
            assert!(
                window.is_window_active(),
                "unfocused pinned popup must regain focus"
            );
            assert!(board(cx).unwrap().read(cx).pinned);
            assert!(window.has_active_dialog(cx));
            assert_eq!(window.focused(cx), Some(dialog_focus));
            assert!(board(cx).unwrap().read(cx).ui_state.clear_confirm_visible());
            assert_eq!(
                board(cx).unwrap().read(cx).active_panel,
                crate::gui::board::ActivePanel::ClipboardList
            );
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn test_hotkey_preserves_recording_then_dismisses_settings(cx: &TestAppContext) {
        install_hidden_test_popup(cx);
        cx.update(crate::gui::tray::send_open_settings);
        cx.run_until_parked();
        cx.update(|cx| {
            board(cx).unwrap().update(cx, |board, _| {
                board.settings_editor.hotkey.recording = true;
            });
        });
        activate_from_hotkey(&cx.to_async(), None);
        cx.run_until_parked();
        cx.update(|cx| {
            assert_eq!(
                cx.windows().len(),
                1,
                "recording must not dismiss the popup"
            );
            let board = board(cx).unwrap();
            assert!(board.read(cx).settings_editor.hotkey.recording);
            board.update(cx, |board, _| {
                board.settings_editor.hotkey.recording = false;
            });
        });
        activate_from_hotkey(&cx.to_async(), None);
        cx.run_until_parked();
        cx.update(|cx| {
            assert!(
                cx.windows().is_empty(),
                "hotkey dismisses the whole settings panel"
            );
        });
    }

    #[gpui_kit::test]
    fn test_transient_popup_reopens_with_fresh_inputs_and_retained_state(cx: &mut TestAppContext) {
        let records = ["first marker", "second marker"]
            .into_iter()
            .enumerate()
            .map(|(ix, text)| {
                ClipboardRecord::new(
                    ix as u64,
                    text.into(),
                    chrono::Local::now(),
                    crate::repository::ContentType::Text,
                )
            })
            .collect();
        let (copy_tx, _copy_rx) = async_channel::unbounded();
        let handle = crate::gui::app::wait_for_test_window(cx, |cx| {
            gpui_kit::init(cx);
            cx.set_global(GlobalSettings::new(Settings::default()));
            cx.set_global(GlobalRepository::new(None));
            bind_application_keys(cx);
            crate::gui::create_window(
                cx,
                Arc::new(RwLock::new(records)),
                Arc::new(Mutex::new(CopyTracker::default())),
                copy_tx,
            )
        })
        .unwrap();
        cx.update(|cx| {
            Popup::install(handle, PopupLifetime::Transient, false, cx);
            assert!(cx.windows().is_empty(), "startup must remain hidden");
            board(cx).unwrap().update(cx, |board, _| {
                board.update_manager.status = UpdateStatus::Checking;
            });
        });

        let retained = cx.update(|cx| board(cx).unwrap());
        let mut previous_input = None;
        for query in ["first", "second"] {
            cx.update(show);
            cx.run_until_parked();
            let handle = cx.read(window_handle).expect("visible popup");
            cx.update_window(handle.into(), |_, window, cx| {
                assert_eq!(cx.windows().len(), 1, "only one popup may exist");
                assert_eq!(board(cx).unwrap().entity_id(), retained.entity_id());
                assert_matches!(
                    retained.read(cx).update_manager.status,
                    UpdateStatus::Checking
                );
                let input = retained.read(cx).search_input.entity_id();
                assert_ne!(
                    previous_input,
                    Some(input),
                    "input subscriptions belong to the new window"
                );
                previous_input = Some(input);
                window.render_frame(cx);
                window.press("/", cx);
                window.input(query, cx);
                window.render_frame(cx);
                assert_eq!(retained.read(cx).search_input.read(cx).value(), query);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, window, cx| {
                assert_eq!(retained.read(cx).last_search_query, query);
                assert_eq!(retained.read(cx).filtered_record_indices.len(), 1);
                // First Escape returns from search to the list, second dismisses.
                window.press("escape", cx);
                window.press("escape", cx);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update(|cx| assert_eq!(cx.windows().len(), 0));
        }
        cx.update(show);
        cx.run_until_parked();
        cx.update(|cx| {
            let handle = window_handle(cx).unwrap();
            let input = retained.read(cx).search_input.entity_id();
            Popup::install(handle, PopupLifetime::Transient, true, cx);
            show(cx);
            assert_eq!(
                retained.read(cx).search_input.entity_id(),
                input,
                "visible startup must keep the surface that consumed the startup token"
            );
            crate::gui::tray::send_open_settings(cx);
            assert_eq!(cx.windows().len(), 1);
            assert_matches!(
                retained.read(cx).active_panel,
                crate::gui::board::ActivePanel::Settings
            );
            crate::gui::tray::send_open_about(cx);
            assert_eq!(cx.windows().len(), 1);
            assert_matches!(
                retained.read(cx).active_panel,
                crate::gui::board::ActivePanel::About
            );
        });
    }
}
