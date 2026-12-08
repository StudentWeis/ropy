#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::{
    sync::{Arc, Mutex, RwLock},
    time::Duration,
};

use gpui_kit::{
    AnyWindowHandle, AppContext, ElementInputHandler, Entity, Focusable, InputEvent, KeyDownEvent,
    KeyUpEvent, Keystroke, TestAppContext,
    component::WindowExt,
    test::{TestInput, TestQueryExt, TestWindowExt},
};
use rust_i18n::t;

use super::{ActivePanel, RopyBoard, filtering::ClearConfirmAction};
use crate::{
    clipboard::{ClipboardWriteError, CopyRequest, CopyTracker},
    config::{ConfirmMode, Settings},
    gui::{repository::GlobalRepository, settings::GlobalSettings},
    repository::{ClipboardRecord, ClipboardRepository},
};

mod preview;
mod shortcut_editor;
mod user_themes;

fn focus_button(
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
    id: impl Into<gpui_kit::ElementId>,
) {
    let id = id.into();
    for _ in 0..40 {
        if window.find(id.clone()).focused() == Some(true) {
            return;
        }
        window.press("tab", cx);
    }
    assert_eq!(
        window.find(id.clone()).focused(),
        Some(true),
        "button {id:?} must be keyboard reachable"
    );
}

#[gpui_kit::test]
fn test_history_buttons_keyboard_activation_does_not_request_copy(cx: &mut TestAppContext) {
    let (handle, board, copies) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for key in ["enter", "space"] {
            focus_button(window, cx, "search-case-sensitive-btn");
            window.press(key, cx);
            assert!(board.read(cx).filter_state.search_options.case_sensitive);
            assert!(board.read(cx).preview_window.is_none());
            assert!(copies.is_empty(), "a focused command must not copy history");
            window.click("search-case-sensitive-btn", cx);
            assert!(!board.read(cx).filter_state.search_options.case_sensitive);
        }
        for layout in crate::config::LayoutMode::all() {
            board.update(cx, |board, cx| {
                board.layout_mode = layout;
                window.focus(&board.focus_handle, cx);
                cx.notify();
            });
            window.render_frame(cx);
            focus_button(window, cx, ("delete-btn", 1_u64));
            window.press("enter", cx);
            assert_eq!(board.read(cx).pending_delete_id, Some(1));
            window.press("escape", cx);
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert!(copies.is_empty());
}

#[gpui_kit::test]
fn test_search_buttons_expose_controlled_toggle_state(cx: &mut TestAppContext) {
    let (handle, board, copies) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for id in [
            "search-case-sensitive-btn",
            "search-whole-word-btn",
            "filter-text-btn",
            "filter-image-btn",
            "filter-files-btn",
            "filter-favorites-btn",
        ] {
            assert_eq!(window.find(id).checked(), Some(false), "{id}");
            window.click(id, cx);
            assert_eq!(window.find(id).checked(), Some(true), "{id}");
            match id {
                "search-case-sensitive-btn" => {
                    assert!(board.read(cx).filter_state.search_options.case_sensitive);
                }
                "search-whole-word-btn" => {
                    assert!(board.read(cx).filter_state.search_options.whole_word);
                }
                "filter-favorites-btn" => assert!(board.read(cx).filter_state.favorites_only),
                "filter-text-btn" => assert_eq!(
                    board.read(cx).filter_state.content_filter,
                    super::search::ContentFilter::Text
                ),
                "filter-image-btn" => assert_eq!(
                    board.read(cx).filter_state.content_filter,
                    super::search::ContentFilter::Image
                ),
                "filter-files-btn" => assert_eq!(
                    board.read(cx).filter_state.content_filter,
                    super::search::ContentFilter::Files
                ),
                _ => unreachable!(),
            }
            window.click(id, cx);
            assert_eq!(window.find(id).checked(), Some(false), "{id}");
            assert!(copies.is_empty());
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert!(copies.is_empty());
}

#[gpui_kit::test]
fn test_pin_and_favorite_buttons_expose_record_and_window_state(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1), record(2).pinned(false)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.favorite_ids = Arc::new([2].into());
            cx.notify();
        });
        window.render_frame(cx);
        for (id, pinned, favorite) in [(1_u64, true, false), (2, false, true)] {
            assert_eq!(window.find(("pin-btn", id)).checked(), Some(pinned));
            assert_eq!(window.find(("favorite-btn", id)).checked(), Some(favorite));
        }
        assert_eq!(window.find("pin-button").checked(), Some(true));
        window.click("pin-button", cx);
        assert_eq!(window.find("pin-button").checked(), Some(false));
        board.update(cx, |board, cx| {
            board.set_confirm_mode(ConfirmMode::PasteImmediately, window);
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(window.find("pin-button").disabled(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_hotkey_recording_unsupported_fn_combination_keeps_recording(cx: &mut TestAppContext) {
    let (handle, board, copies) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("settings-button", cx);
        window.click("hotkey-record-button", cx);
        let before = board.read(cx).settings_editor.pending_hotkey.clone();
        window.press("fn-a", cx);
        assert!(board.read(cx).settings_editor.hotkey.recording);
        assert_eq!(board.read(cx).settings_editor.pending_hotkey, before);
        window.press("ctrl-shift-a", cx);
        assert!(!board.read(cx).settings_editor.hotkey.recording);
        assert_eq!(
            board.read(cx).settings_editor.pending_hotkey,
            if cfg!(target_os = "macos") {
                "control+shift+a"
            } else {
                "ctrl+shift+a"
            }
        );
        assert!(copies.is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_grid_large_history_uses_one_extent_and_reveals_distant_selection(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings.layout.mode = crate::config::LayoutMode::Grid;
    let (handle, board, _) =
        open_board_with_settings(cx, (1..=10_000).map(record).collect(), settings);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            board
                .read(cx)
                .grid_scroll_handle
                .bounds_for_item(0)
                .is_some()
        );
        assert!(
            board
                .read(cx)
                .grid_scroll_handle
                .bounds_for_item(1)
                .is_none(),
            "the scroll owner should contain one extent, not one placeholder per history record"
        );
        board.update(cx, |board, cx| {
            board.selected_index = 9_999;
            board.reveal_selected_record();
            window.focus(&board.focus_handle, cx);
            cx.notify();
        });
        window.render_frame(cx);
        assert!(
            board.read(cx).grid_scroll_handle.offset().y < gpui_kit::px(-100_000.),
            "offset {:?}, viewport {:?}, extent {:?}",
            board.read(cx).grid_scroll_handle.offset(),
            board.read(cx).grid_scroll_handle.bounds(),
            board.read(cx).grid_scroll_handle.bounds_for_item(0)
        );
        let selected_id = board.read(cx).filtered_record_id_at(9_999).unwrap();
        assert!(window.find(("delete-btn", selected_id)).visible());
        window.press("up", cx);
        let selected_id = board
            .read(cx)
            .filtered_record_id_at(board.read(cx).selected_index)
            .unwrap();
        assert!(window.find(("delete-btn", selected_id)).visible());
        let offset_before_wheel = board.read(cx).grid_scroll_handle.offset().y;
        window.scroll(
            "records-grid-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(200.))),
            cx,
        );
        assert!(board.read(cx).grid_scroll_handle.offset().y > offset_before_wheel);
        board.update(cx, |board, cx| {
            board
                .search_input
                .update(cx, |input, cx| input.set_value("record 10000", window, cx));
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(board.read(cx).filtered_record_len(), 1);
        assert!(window.find(("delete-btn", 10_000_u64)).visible());
        assert_eq!(
            board.read(cx).grid_scroll_handle.offset().y,
            gpui_kit::px(0.)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_history_mutation_duplicate_favorite_does_not_toggle_back(cx: &TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    let record = repo.save_text("favorite once".into()).unwrap();
    let (_, board, _) = open_board(cx, vec![record.clone()]);
    cx.update(|cx| {
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        board.update(cx, |board, cx| {
            board.toggle_record_favorite(record.id, cx);
            board.toggle_record_favorite(record.id, cx);
            assert!(
                repo.favorite_ids().unwrap().is_empty(),
                "UI handlers must return before storage work runs"
            );
        });
    });
    cx.run_until_parked();
    assert!(repo.favorite_ids().unwrap().contains(&record.id));
    cx.update(|cx| assert!(board.read(cx).favorite_ids.contains(&record.id)));
}

#[gpui_kit::test]
fn test_history_clear_confirmation_reports_failure_and_retry_clears(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    let saved = repo.save_text("clear me".into()).unwrap();
    let (handle, board, _) = open_board(cx, vec![saved]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.open_clear_confirm(ClearConfirmAction::AllHistory, window, cx);
        });
        window.render_frame(cx);
        window.click("ok", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("history-operation-error").visible());
        assert_eq!(board.read(cx).filtered_record_len(), 1);
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        board.update(cx, |board, cx| {
            board.open_clear_confirm(ClearConfirmAction::AllHistory, window, cx);
        });
        window.render_frame(cx);
        window.click("ok", cx);
        assert_eq!(
            repo.count().unwrap(),
            1,
            "clear must not run on the event thread"
        );
        assert!(window.find("history-operation-pending").visible());
        let id = board.read(cx).filtered_record_id_at(0).unwrap();
        assert_eq!(window.find(("delete-btn", id)).disabled(), Some(true));
        assert_eq!(window.find(("favorite-btn", id)).disabled(), Some(true));
        assert_eq!(window.find(("pin-btn", id)).disabled(), Some(true));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(repo.count().unwrap(), 0);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(board.read(cx).filtered_record_len(), 0);
        assert!(window.try_find("history-operation-error").is_none());
        assert!(window.try_find("history-operation-pending").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_history_mutation_failure_is_visible_and_retry_succeeds(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        board.update(cx, |board, cx| board.toggle_record_pin(123, cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("history-operation-error").visible());
    })
    .unwrap();
    let record = repo.save_text("retry".into()).unwrap();
    cx.update(|cx| board.update(cx, |board, cx| board.toggle_record_pin(record.id, cx)));
    cx.run_until_parked();
    assert!(repo.get_by_id(record.id).unwrap().unwrap().pinned);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("history-operation-error").is_none());
    })
    .unwrap();
}

fn open_board(
    cx: &TestAppContext,
    records: Vec<ClipboardRecord>,
) -> (
    AnyWindowHandle,
    Entity<RopyBoard>,
    async_channel::Receiver<CopyRequest>,
) {
    open_board_with_settings(cx, records, Settings::default())
}

fn open_board_with_settings(
    cx: &TestAppContext,
    records: Vec<ClipboardRecord>,
    settings: Settings,
) -> (
    AnyWindowHandle,
    Entity<RopyBoard>,
    async_channel::Receiver<CopyRequest>,
) {
    let (tx, rx) = async_channel::unbounded();
    cx.update(|cx| {
        gpui_kit::init(cx);
        // Entrance animations use wall-clock time; keep hitboxes stable between
        // the pointer move, mouse-down and mouse-up frames in interaction tests.
        cx.set_reduce_motion(true);
        cx.set_global(GlobalSettings::new(settings));
        cx.set_global(GlobalRepository::new(None));
        super::bind_application_keys(cx);
    });
    let (window, board) = crate::gui::app::wait_for_test_window(cx, |cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let mut board = RopyBoard::new(
                    Arc::new(RwLock::new(records)),
                    Arc::new(Mutex::new(CopyTracker::default())),
                    tx,
                    window,
                    cx,
                );
                board.activated = true;
                board.pinned = true;
                board
            })
        })
    })
    .expect("open board");
    (window, board, rx)
}

#[gpui_kit::test]
fn test_shortcuts_editor_opens_from_help_and_returns_without_changes(cx: &mut TestAppContext) {
    let (handle, _, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("help-button", cx);
        window.click("customize-shortcuts", cx);
        assert!(window.find("shortcuts-apply").label().is_some());
        window.click("shortcuts-back", cx);
        assert!(window.find("customize-shortcuts").label().is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_help_columns_align_with_their_header(cx: &mut TestAppContext) {
    let (handle, _, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("help-button", cx);
        window.render_frame(cx);
        let keys_header = window.find("help-keys-header").bounds();
        let action_header = window.find("help-action-header").bounds();
        let row_keys = window.find("help-keys-board::FocusSearch").bounds();
        let row_action = window.find("help-action-board::FocusSearch").bounds();
        assert_eq!(row_keys.origin.x, keys_header.origin.x, "key column start");
        assert_eq!(
            row_keys.size.width, keys_header.size.width,
            "key column width"
        );
        assert_eq!(
            row_action.origin.x, action_header.origin.x,
            "action column start"
        );
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn test_history_override_disables_d_and_keeps_delete(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings
        .keybindings
        .history
        .insert("delete_record".into(), vec!["delete".into()]);
    let (handle, board, _) = open_board_with_settings(cx, vec![record(1)], settings);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        window.press("delete", cx);
        assert_eq!(board.read(cx).pending_delete_id, Some(1));
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_history_override_preserves_search_navigation_and_labels_its_keys(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings
        .keybindings
        .history
        .insert("select_next".into(), vec!["n".into()]);
    let (handle, board, _) =
        open_board_with_settings(cx, vec![record(1), record(2), record(3)], settings);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.press("j", cx);
        assert_eq!(board.read(cx).selected_index, 0);
        window.press("n", cx);
        assert_eq!(board.read(cx).selected_index, 1);
        window.press("/", cx);
        window.press("down", cx);
        assert_eq!(board.read(cx).selected_index, 2);
        window.input("n", cx);
        assert_eq!(board.read(cx).search_input.read(cx).value(), "n");

        window.click("help-button", cx);
        let label = window
            .find("board::SelectPrev")
            .label()
            .unwrap()
            .to_string();
        assert!(
            label.contains(t!("help_search_binding", keys = "\u{2193}").as_ref()),
            "{label}"
        );
        assert!(label.contains(" / N"), "{label}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_history_conflict_disables_history_and_shows_repair_message(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings
        .keybindings
        .history
        .insert("delete_record".into(), vec!["j".into()]);
    let (handle, board, _) = open_board_with_settings(cx, vec![record(1), record(2)], settings);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window
            .find("keybindings-error")
            .label()
            .unwrap()
            .to_string();
        let label = |id: &str| {
            crate::gui::board::actions::shortcuts::history_shortcuts()
                .into_iter()
                .find(|shortcut| shortcut.id == id)
                .map_or_else(|| id.to_owned(), |shortcut| shortcut.label.to_string())
        };
        assert!(message.contains(&label("delete_record")), "{message}");
        assert!(message.contains(&label("select_next")), "{message}");
        assert!(message.contains("config.toml"), "{message}");
        for key in ["j", "d", "delete"] {
            window.press(key, cx);
        }
        assert_eq!(board.read(cx).selected_index, 0);
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        window.focus(&board.read(cx).search_input.focus_handle(cx), cx);
        window.press("down", cx);
        assert_eq!(board.read(cx).selected_index, 1);
        window.input("d", cx);
        assert_eq!(board.read(cx).search_input.read(cx).value(), "d");
        window.press("escape", cx);
        assert!(
            !board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_history_config_rebinds_quick_select_target(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings
        .keybindings
        .history
        .insert("confirm_record_2".into(), vec!["ctrl-2".into()]);
    let (handle, board, rx) = open_board_with_settings(cx, vec![record(1), record(2)], settings);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("2", cx);
        assert!(!board.read(cx).copy_in_progress);
        window.press("ctrl-2", cx);
        assert!(board.read(cx).copy_in_progress);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(matches!(rx.try_recv().unwrap(), CopyRequest::Text { text, .. } if text == "record 1"));
}

#[gpui_kit::test]
fn test_filter_content_preserves_selected_copy(cx: &mut TestAppContext) {
    assert_filter_preserves_selected_copy(cx, "filter-text-btn");
}

#[gpui_kit::test]
fn test_filter_favorites_preserves_selected_copy(cx: &mut TestAppContext) {
    assert_filter_preserves_selected_copy(cx, "filter-favorites-btn");
}

#[gpui_kit::test]
fn test_filter_query_preserves_selected_copy(cx: &mut TestAppContext) {
    assert_filter_preserves_selected_copy(cx, "query");
}

fn assert_filter_preserves_selected_copy(cx: &mut TestAppContext, filter: &'static str) {
    let mut excluded = record(3);
    excluded.content = "other".into();
    if filter == "filter-text-btn" {
        excluded.content_type = crate::repository::ContentType::Image;
    }
    let (handle, board, rx) = open_board(cx, vec![record(1), record(2), excluded]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.favorite_ids = Arc::new([1, 2].into());
            window.focus(&board.focus_handle, cx);
        });
        window.render_frame(cx);
        window.press("down", cx);
        assert_eq!(board.read(cx).filtered_record_id_at(1), Some(2));
        if filter == "query" {
            window.press("/", cx);
            window.input("record", cx);
        } else {
            window.click(filter, cx);
        }
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(board.read(cx).filtered_record_len(), 2);
        let view = board.read(cx);
        assert_eq!(view.filtered_record_id_at(view.selected_index), Some(2));
        if filter == "query" {
            window.press("enter", cx);
            assert!(board.read(cx).focus_handle.is_focused(window));
            assert!(!board.read(cx).copy_in_progress);
            assert_eq!(board.read(cx).search_input.read(cx).value(), "record");
            let view = board.read(cx);
            assert_eq!(view.filtered_record_id_at(view.selected_index), Some(2));
        }
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(matches!(rx.try_recv().unwrap(), CopyRequest::Text { text, .. } if text == "record 2"));
}

fn record(id: u64) -> ClipboardRecord {
    // Keep newest-first ordering independent of the platform clock's resolution.
    let timestamp = 1_700_000_000 + i64::try_from(id).unwrap();
    ClipboardRecord::new(
        id,
        format!("record {id}"),
        chrono::DateTime::from_timestamp(timestamp, 0)
            .unwrap()
            .with_timezone(&chrono::Local),
        crate::repository::ContentType::Text,
    )
    .pinned(true)
}

#[gpui_kit::test]
fn test_history_settings_recovery_does_not_restore_default_delete_binding(cx: &mut TestAppContext) {
    let (handle, board, _) =
        open_board_with_settings(cx, vec![record(1)], Settings::recovery_defaults());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for key in ["d", "delete"] {
            window.press(key, cx);
        }
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        window.focus(&board.read(cx).search_input.focus_handle(cx), cx);
        window.input("d", cx);
        assert_eq!(board.read(cx).search_input.read(cx).value(), "d");
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_shortcuts_with_modifiers_do_not_delete_or_copy(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for key in ["ctrl-d", "alt-d", "cmd-d", "shift-d", "ctrl-1"] {
            window.press(key, cx);
            assert!(!board.read(cx).ui_state.delete_confirm_visible(), "{key}");
            assert!(!board.read(cx).copy_in_progress, "{key}");
        }
        window.press("d", cx);
        assert!(board.read(cx).ui_state.delete_confirm_visible());
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rx.try_recv().is_err());
}

#[gpui_kit::test]
fn test_board_delete_alias_obeys_registered_keymap(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Removing a shortcut must remove its behavior as well: there must not
        // be a second, handwritten dispatcher behind GPUI's keymap.
        cx.clear_key_bindings();
        cx.bind_keys([gpui_kit::KeyBinding::new(
            "x",
            super::actions::DeleteRecord,
            None,
        )]);
        window.press("d", cx);
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        window.press("x", cx);
        assert_eq!(board.read(cx).pending_delete_id, Some(1));
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_navigation_aliases_preserve_search_input(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1), record(2), record(3)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("j", cx);
        assert_eq!(board.read(cx).selected_index, 1);
        window.press("down", cx);
        assert_eq!(board.read(cx).selected_index, 2);
        window.press("k", cx);
        window.press("up", cx);
        assert_eq!(board.read(cx).selected_index, 0);

        window.press("/", cx);
        window.press("down", cx);
        assert_eq!(board.read(cx).selected_index, 1);
        window.press("up", cx);
        assert_eq!(board.read(cx).selected_index, 0);
        window.input("jdkflhpq12345 /", cx);
        assert_eq!(
            board.read(cx).search_input.read(cx).value(),
            "jdkflhpq12345 /"
        );
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        assert!(board.read(cx).preview_window.is_none());
        assert!(board.read(cx).pinned);
        assert_eq!(board.read(cx).active_panel, ActivePanel::ClipboardList);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rx.try_recv().is_err());
}

#[gpui_kit::test]
fn test_board_grid_navigation_aliases_share_actions(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1), record(2)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, _| {
            board.layout_mode = crate::config::LayoutMode::Grid;
        });
        window.render_frame(cx);
        window.press("l", cx);
        assert_eq!(board.read(cx).selected_index, 1);
        window.press("left", cx);
        assert_eq!(board.read(cx).selected_index, 0);
        window.press("right", cx);
        assert_eq!(board.read(cx).selected_index, 1);
        window.press("h", cx);
        assert_eq!(board.read(cx).selected_index, 0);
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_masonry_horizontal_navigation_stays_at_edges(cx: &mut TestAppContext) {
    let mut image = record(4);
    image.content_type = crate::repository::ContentType::Image;
    let mut settings = Settings::default();
    settings.layout.mode = crate::config::LayoutMode::Grid;
    let (handle, board, _) =
        open_board_with_settings(cx, vec![image, record(3), record(2), record(1)], settings);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.selected_index = 2;
            window.focus(&board.focus_handle, cx);
        });
        window.render_frame(cx);
        let view = board.read(cx);
        let layout = view
            .grid_layout
            .layout(&view.filtered_record_indices, &view.records);
        assert!(layout.bounds[2].left() > layout.bounds[3].left());
        window.press("right", cx);
        assert_eq!(board.read(cx).selected_index, 2);
        window.press("left", cx);
        assert_eq!(board.read(cx).selected_index, 3);
        window.press("left", cx);
        assert_eq!(board.read(cx).selected_index, 3);
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_help_reflects_registered_shortcuts(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("help-button", cx);
        assert_eq!(board.read(cx).active_panel, ActivePanel::Help);
        assert!(
            window
                .find("board::DeleteRecord")
                .label()
                .unwrap()
                .ends_with(" / D")
        );
        let enter_key = if cfg!(target_os = "macos") {
            "\u{23ce}"
        } else {
            "Enter"
        };
        assert_eq!(
            window.find("board::FocusList").label(),
            Some(
                format!(
                    "{}: {}",
                    t!("help_focus_list"),
                    t!("help_search_binding", keys = enter_key),
                )
                .as_str()
            ),
        );

        cx.clear_key_bindings();
        cx.bind_keys([gpui_kit::KeyBinding::new(
            "x",
            super::actions::DeleteRecord,
            None,
        )]);
        window.render_frame(cx);
        assert_eq!(
            window.find("board::DeleteRecord").label(),
            Some(format!("{}: X", t!("help_delete")).as_str()),
        );
        window.press("x", cx);
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_dialog_suspends_history_shortcuts(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1), record(2)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        let pending_delete_id = board.read(cx).pending_delete_id;
        assert!(pending_delete_id.is_some());
        for key in ["j", "down", "f", "p", "alt-f", "1", "q"] {
            window.press(key, cx);
            assert_eq!(board.read(cx).selected_index, 0, "{key}");
            assert_eq!(board.read(cx).pending_delete_id, pending_delete_id, "{key}");
            assert!(board.read(cx).pinned, "{key}");
            assert!(board.read(cx).favorite_ids.is_empty(), "{key}");
            assert!(!board.read(cx).filter_state.favorites_only, "{key}");
            assert!(!board.read(cx).copy_in_progress, "{key}");
        }
        window.press("escape", cx);
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        window.press("j", cx);
        assert_eq!(board.read(cx).selected_index, 1);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rx.try_recv().is_err());
}

#[gpui_kit::test]
fn test_board_unmodified_numbers_copy_corresponding_records(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, (1..=5).map(record).collect());
    for (key, expected) in [
        ("1", "record 5"),
        ("2", "record 4"),
        ("3", "record 3"),
        ("4", "record 2"),
        ("5", "record 1"),
    ] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press(key, cx);
        })
        .unwrap();
        cx.run_until_parked();
        let request = rx.try_recv().expect("bare number must request a copy");
        cx.update(|cx| board.update(cx, |board, _| board.invalidate_copy_confirmation()));
        let actual = match &request {
            CopyRequest::Text { text, .. } => Some(text.as_str()),
            _ => None,
        };
        assert_eq!(actual, Some(expected), "{key}");
    }
}

#[gpui_kit::test]
fn test_search_blur_during_composition_preserves_query_on_return(cx: &mut TestAppContext) {
    for (panel, open_button, back_button) in [
        (ActivePanel::Settings, "settings-button", "cancel-button"),
        (ActivePanel::About, "about-button", "back-button"),
        (ActivePanel::Help, "help-button", "help-back-button"),
    ] {
        let mut matching = record(1);
        matching.content = "ni好".into();
        let mut other = record(2);
        other.content = "ni".into();
        let (handle, board, _) = open_board(cx, vec![matching, other]);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("/", cx);
            assert!(
                board
                    .read(cx)
                    .search_input
                    .focus_handle(cx)
                    .is_focused(window)
            );
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let search = board.read(cx).search_input.clone();
            {
                let handler = ElementInputHandler::new(gpui_kit::Bounds::default(), search);
                let mut input = TestInput::new(handler, window);
                input.compose_text(None, "ni", Some(2..2), cx);
                assert_eq!(input.marked_text_range(cx), Some(0..2));
            }
            window.click(open_button, cx);
            assert_eq!(board.read(cx).active_panel, panel);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let search = board.read(cx).search_input.clone();
            let handler = ElementInputHandler::new(gpui_kit::Bounds::default(), search.clone());
            assert_eq!(TestInput::new(handler, window).marked_text_range(cx), None);
            window.click(back_button, cx);
            window.press("/", cx);
            assert_eq!(search.read(cx).value(), "ni");
            window.input("好", cx);
            assert_eq!(search.read(cx).value(), "ni好");
        })
        .unwrap();
        cx.run_until_parked();
        board.read_with(cx, |board, _| {
            assert_eq!(board.filtered_record_len(), 1);
            assert_eq!(board.filtered_record_id_at(0), Some(1));
        });
    }
}

#[gpui_kit::test]
fn test_search_enter_focuses_list_and_escape_clears_query(cx: &mut TestAppContext) {
    let mut first = record(3);
    first.content = "match first".into();
    let mut second = record(2);
    second.content = "match second".into();
    let mut other = record(1);
    other.content = "other entry".into();
    let (handle, board, rx) = open_board(cx, vec![first, second, other]);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("/", cx);
        window.input("match", cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        assert_eq!(board.read(cx).filtered_record_len(), 2);
        // Shift+Enter in search must not confirm while typing.
        window.press("shift-enter", cx);
        assert!(
            board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
        assert!(!board.read(cx).copy_in_progress);

        // Down adjusts selection while keeping focus in search.
        window.press("down", cx);
        assert_eq!(board.read(cx).selected_index, 1);
        assert!(
            board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );

        // Enter commits search and moves focus to the list without copying.
        window.press("enter", cx);
        assert!(board.read(cx).focus_handle.is_focused(window));
        assert!(
            !board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
        assert_eq!(board.read(cx).search_input.read(cx).value(), "match");
        assert_eq!(board.read(cx).filtered_record_len(), 2);
        assert_eq!(board.read(cx).filtered_record_id_at(1), Some(2));
        assert!(!board.read(cx).copy_in_progress);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rx.try_recv().is_err());

    cx.update_window(handle, |_, window, cx| {
        // Now in list mode, Shift+Enter confirms the selected filtered record.
        window.press("shift-enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        matches!(rx.try_recv().unwrap(), CopyRequest::Text { text, .. } if text == "match second")
    );
    cx.update(|cx| board.update(cx, |board, _| board.invalidate_copy_confirmation()));

    cx.update_window(handle, |_, window, cx| {
        // Escape in search clears the query, restores full history, and focuses the list.
        window.press("/", cx);
        assert!(
            board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
        window.press("escape", cx);
        assert!(board.read(cx).focus_handle.is_focused(window));
        assert!(board.read(cx).search_input.read(cx).value().is_empty());
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        board.read_with(cx, |board, _| board.filtered_record_len()),
        3
    );
}

#[gpui_kit::test]
fn test_board_delete_key_preserves_search_text_editing_and_opens_confirmation(
    cx: &mut TestAppContext,
) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("/", cx);
        window.input("rrecord 1", cx);
        window.press("home", cx);
        window.press("delete", cx);
        assert_eq!(board.read(cx).search_input.read(cx).value(), "record 1");
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        window.press("escape", cx);
        window.press("delete", cx);
        assert!(board.read(cx).ui_state.delete_confirm_visible());
        assert_eq!(board.read(cx).pending_delete_id, Some(1));
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_search_horizontal_arrows_move_text_cursor(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("/", cx);
        window.input("ab", cx);
        window.press("left", cx);
        window.input("x", cx);
        assert_eq!(board.read(cx).search_input.read(cx).value(), "axb");
        window.press("right", cx);
        window.input("y", cx);
        assert_eq!(board.read(cx).search_input.read(cx).value(), "axby");
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_search_input_ime_composition_commit_cancel_and_unmark(cx: &mut TestAppContext) {
    let mut matching = record(1);
    matching.content = "你好世界".to_string();
    let mut other = record(2);
    other.content = "alpha".to_string();
    let (handle, board, _) = open_board(cx, vec![matching, other]);

    let filtered_ids = |cx: &mut TestAppContext| {
        board.read_with(cx, |b, _| {
            let records = b.records.read().unwrap();
            b.filtered_record_indices
                .iter()
                .map(|&idx| records[idx].id)
                .collect::<Vec<_>>()
        })
    };

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("/", cx);
        let search_input = board.read(cx).search_input.clone();
        let mut input = TestInput::new(
            ElementInputHandler::new(gpui_kit::Bounds::default(), search_input.clone()),
            window,
        );

        // Preedit then commit Chinese text
        input.compose_text(None, "nihao", Some(5..5), cx);
        assert_eq!(input.marked_text_range(cx), Some(0..5));
        assert_eq!(search_input.read(cx).value(), "nihao");

        input.commit_text("你好", cx);
        assert_eq!(input.marked_text_range(cx), None);
        assert_eq!(search_input.read(cx).value(), "你好");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(filtered_ids(cx), vec![1]);

    cx.update_window(handle, |_, window, cx| {
        let search_input = board.read(cx).search_input.clone();
        let mut input = TestInput::new(
            ElementInputHandler::new(gpui_kit::Bounds::default(), search_input.clone()),
            window,
        );

        // Preedit then cancel with empty composition text
        input.compose_text(None, "shijie", Some(6..6), cx);
        assert_eq!(input.marked_text_range(cx), Some(2..8));
        input.compose_text(None, "", None, cx);
        assert_eq!(input.marked_text_range(cx), None);
        assert_eq!(search_input.read(cx).value(), "你好");

        // Preedit retained via unmark_text must still notify search filtering
        input.compose_text(None, "世界", Some(2..2), cx);
        assert_eq!(input.marked_text_range(cx), Some(2..4));
        input.unmark_text(cx);
        assert_eq!(input.marked_text_range(cx), None);
        assert_eq!(search_input.read(cx).value(), "你好世界");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(filtered_ids(cx), vec![1]);
}

#[gpui_kit::test]
fn test_board_delete_key_does_not_open_record_dialog_behind_clear_dialog(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.open_clear_confirm(ClearConfirmAction::AllHistory, window, cx);
        });
        window.render_frame(cx);
        window.press("delete", cx);
        assert!(board.read(cx).ui_state.clear_confirm_visible());
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        assert_eq!(board.read(cx).pending_delete_id, None);
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_space_preview_release_after_search_focus_hides_preview(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, _| {
            board.settings_editor.panel_state.space_preview_enabled = true;
        });
        window.render_frame(cx);
        window.dispatch_event(
            KeyDownEvent {
                keystroke: Keystroke::parse("space").unwrap(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(board.read(cx).preview_window.is_some());
        window.press("/", cx);
        assert!(
            board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
        window.dispatch_event(
            KeyUpEvent {
                keystroke: Keystroke::parse("space").unwrap(),
            }
            .to_platform_input(),
            cx,
        );
        assert!(board.read(cx).preview_window.is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_preview_release_follows_configured_binding(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings
        .keybindings
        .history
        .insert("preview_selection".into(), vec!["v".into()]);
    let (handle, board, _) = open_board_with_settings(cx, vec![record(1)], settings);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, _| {
            board.settings_editor.panel_state.space_preview_enabled = true;
        });
        window.render_frame(cx);
        window.dispatch_event(
            KeyDownEvent {
                keystroke: Keystroke::parse("v").unwrap(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(board.read(cx).preview_window.is_some());
        window.focus(&board.read(cx).search_input.focus_handle(cx), cx);
        window.render_frame(cx);
        for (key, visible) in [("space", true), ("shift-v", false)] {
            window.dispatch_event(
                KeyUpEvent {
                    keystroke: Keystroke::parse(key).unwrap(),
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(board.read(cx).preview_window.is_some(), visible, "{key}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_space_preview_deactivation_hides_preview_in_pinned_window(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        board.update(cx, |board, _| {
            board.settings_editor.panel_state.space_preview_enabled = true;
        });
        window.render_frame(cx);
        window.dispatch_event(
            KeyDownEvent {
                keystroke: Keystroke::parse("space").unwrap(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.read(|cx| assert!(board.read(cx).preview_window.is_some()));
    gpui_kit::VisualTestContext::from_window(handle, cx).deactivate_window();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    cx.read(|cx| {
        assert!(board.read(cx).preview_window.is_none());
        assert!(board.read(cx).pinned);
    });
}

#[gpui_kit::test]
fn test_about_content_centers_in_body_and_update_row(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, _| {
            board.update_manager.managed = true;
            board.update_manager.status = crate::updater::models::UpdateStatus::Idle;
        });
        window.render_frame(cx);
        window.click("about-button", cx);
        assert!(
            window.try_find("about-update-status").is_none(),
            "idle must show only the check button, not a duplicate command label"
        );
        let body = window.find("about-content").bounds();
        let action = window.find("update-check-button").bounds();
        assert!((action.center().x - body.center().x).abs() < gpui_kit::px(1.));

        board.update(cx, |board, _| {
            board.update_manager.status = crate::updater::models::UpdateStatus::UpToDate;
        });
        window.render_frame(cx);
        let body = window.find("about-content").bounds();
        let logo = window.find("about-logo").bounds();
        let social = window.find("about-social-links").bounds();
        let status = window.find("about-update-status").bounds();
        let action = window.find("update-check-button").bounds();
        assert!((logo.center().x - body.center().x).abs() < gpui_kit::px(1.));
        assert!(((status.left() + action.right()) / 2. - body.center().x).abs() < gpui_kit::px(1.));
        assert!(
            ((logo.top() + social.bottom()) / 2. - body.center().y).abs() < gpui_kit::px(1.),
            "content must be vertically centered below the header"
        );
    })
    .unwrap();

    cx.simulate_window_resize(
        handle,
        gpui_kit::size(gpui_kit::px(400.), gpui_kit::px(360.)),
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let body = window.find("about-content").bounds();
        let logo = window.find("about-logo").bounds();
        assert!(logo.top() >= body.top(), "overflow must not clip the logo");
        window.scroll(
            "about-content",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-1000.))),
            cx,
        );
        let social = window.find("about-social-links").bounds();
        assert!(social.top() >= body.top());
        assert!(
            social.bottom() <= body.bottom(),
            "social links must remain reachable: body {body:?}, social {social:?}"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_board_controls_expose_localized_accessible_names(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for (id, label) in [
            ("pin-button", t!("unpin")),
            ("help-button", t!("help_title")),
            ("about-button", t!("about_title")),
            ("settings-button", t!("settings_button")),
            ("filter-text-btn", t!("filter_text")),
            ("filter-image-btn", t!("filter_image")),
            ("filter-files-btn", t!("filter_files")),
            ("filter-favorites-btn", t!("filter_favorites")),
            ("search-case-sensitive-btn", t!("search_case_sensitive")),
            ("search-whole-word-btn", t!("search_match_whole_word")),
        ] {
            assert_eq!(window.find(id).label(), Some(label.as_ref()), "{id}");
        }
        assert_eq!(
            window
                .find(("input", board.read(cx).search_input.entity_id()))
                .label(),
            Some(t!("search_records").as_ref())
        );
        window.click("about-button", cx);
        for (id, label) in [
            ("github-button", t!("about_github_tooltip")),
            ("xiaohongshu-button", t!("about_xiaohongshu_tooltip")),
        ] {
            assert_eq!(window.find(id).label(), Some(label.as_ref()), "{id}");
        }
        window.click("back-button", cx);
        window.click("settings-button", cx);
        for (id, label) in [
            ("cancel-button", t!("back")),
            ("autostart-toggle", t!("settings_autostart")),
            ("confirm-mode-toggle", t!("settings_paste_immediately")),
            ("hover-preview-toggle", t!("settings_hover_preview")),
            ("space-preview-toggle", t!("settings_space_preview")),
            ("auto-check-toggle", t!("update_auto_check")),
            ("include-prerelease-toggle", t!("update_include_prerelease")),
            ("max-history-save-button", t!("settings_max_history_save")),
            ("max-storage-save-button", t!("settings_max_storage_save")),
        ] {
            assert_eq!(window.find(id).label(), Some(label.as_ref()), "{id}");
        }
        let editor = &board.read(cx).settings_editor;
        assert_eq!(
            window
                .find_by_label(t!("settings_window_opacity").as_ref())
                .role(),
            Some(gpui_kit::Role::Slider)
        );
        for (input, label) in [
            (
                &editor.settings_max_history_input,
                t!("settings_max_history"),
            ),
            (
                &editor.settings_max_storage_input,
                t!("settings_max_storage"),
            ),
        ] {
            assert_eq!(
                window.find(("input", input.entity_id())).label(),
                Some(label.as_ref())
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_opacity_slider_state_change_without_pointer_events_is_saved(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        cx.set_global(GlobalSettings::at_path(
            Settings::default(),
            Some(directory.path().join("config.toml")),
        ));
    });
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| board.open_settings_panel(window, cx));
        // GPUI 0.8 accessibility increment/decrement calls set_value without
        // emitting SliderEvent::Change or a pointer-release event.
        let slider = board
            .read(cx)
            .settings_editor
            .settings_window_opacity_slider
            .clone();
        slider.update(cx, |slider, cx| slider.set_value(99., window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.read(|cx| {
        assert_eq!(board.read(cx).settings_editor.window_opacity_percent, 99);
        assert_eq!(
            GlobalSettings::read(cx, |settings| settings.window.opacity_percent),
            99
        );
    });
    assert_eq!(
        Settings::load_from_dir(directory.path())
            .unwrap()
            .window
            .opacity_percent,
        99
    );
}

#[gpui_kit::test]
fn test_opacity_pointer_preview_waits_for_release_outside_slider(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        cx.set_global(GlobalSettings::at_path(
            Settings::default(),
            Some(directory.path().join("config.toml")),
        ));
    });
    cx.simulate_window_resize(
        handle,
        gpui_kit::size(gpui_kit::px(600.), gpui_kit::px(1200.)),
    );
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| board.open_settings_panel(window, cx));
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        let bounds = window
            .find_by_label(t!("settings_window_opacity").as_ref())
            .bounds();
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position: gpui_kit::point(
                    bounds.left() + bounds.size.width / 2.,
                    bounds.center().y,
                ),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.read(|cx| {
        assert!(board.read(cx).settings_editor.window_opacity_percent < 100);
        assert_eq!(
            GlobalSettings::read(cx, |settings| settings.window.opacity_percent),
            100
        );
    });
    assert!(!directory.path().join("config.toml").exists());
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position: gpui_kit::point(gpui_kit::px(1.), gpui_kit::px(1.)),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    let preview = cx.read(|cx| board.read(cx).settings_editor.window_opacity_percent);
    assert_eq!(
        Settings::load_from_dir(directory.path())
            .unwrap()
            .window
            .opacity_percent,
        preview
    );
}

#[gpui_kit::test]
fn test_opacity_slider_save_failure_restores_state_and_preview(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        // A directory at the file destination makes replacement fail.
        cx.set_global(GlobalSettings::at_path(
            Settings::default(),
            Some(directory.path().to_path_buf()),
        ));
    });
    cx.update_window(handle, |_, window, cx| {
        let slider = board
            .read(cx)
            .settings_editor
            .settings_window_opacity_slider
            .clone();
        slider.update(cx, |slider, cx| slider.set_value(99., window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.read(|cx| {
        let editor = &board.read(cx).settings_editor;
        assert_eq!(editor.window_opacity_percent, 100);
        assert_eq!(
            editor
                .settings_window_opacity_slider
                .read(cx)
                .value()
                .start(),
            100.
        );
        assert_eq!(
            GlobalSettings::read(cx, |settings| settings.window.opacity_percent),
            100
        );
    });
}

#[gpui_kit::test]
fn test_settings_controls_share_aligned_frames(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    let directory = tempfile::tempdir().unwrap();
    let repository = ClipboardRepository::open(
        &directory.path().join("db.redb"),
        directory.path().join("images"),
    )
    .unwrap();
    cx.update(|cx| cx.set_global(GlobalRepository::new(Some(Arc::new(repository)))));
    cx.simulate_window_resize(
        handle,
        gpui_kit::size(gpui_kit::px(400.), gpui_kit::px(550.)),
    );
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| board.open_settings_panel(window, cx));
        window.render_frame(cx);
        let editor = &board.read(cx).settings_editor;
        let theme = window.within("theme-select").find("input").bounds();
        for entity_id in [
            editor.language_select.entity_id(),
            editor.layout_select.entity_id(),
        ] {
            let control = window.within(("select", entity_id)).find("input").bounds();
            assert_eq!(control.size, theme.size);
            assert_eq!(control.right(), theme.right());
        }
        let hotkey = window
            .find(("input", editor.settings_activation_key_input.entity_id()))
            .bounds();
        assert_eq!(hotkey.size, theme.size);
        assert_eq!(hotkey.right(), theme.right());
        assert!(theme.right() <= window.viewport_size().width);
        assert_eq!(
            window.find("follow-system-toggle").bounds().size,
            window.find("confirm-mode-toggle").bounds().size
        );
        let language_id = ("select", editor.language_select.entity_id());
        window.click(language_id, cx);
        assert_eq!(window.find(language_id).expanded(), Some(true));
        window.press("escape", cx);
        assert_eq!(window.find(language_id).expanded(), Some(false));
        window.click("hotkey-record-button", cx);
        assert!(board.read(cx).settings_editor.hotkey.recording);
        window.press("escape", cx);
        assert!(!board.read(cx).settings_editor.hotkey.recording);
        assert_eq!(board.read(cx).active_panel, ActivePanel::Settings);
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_appearance_settings_show_only_choices_for_current_mode(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.open_settings_panel(window, cx);
        });
        window.render_frame(cx);
        assert!(window.find("follow-system-toggle").visible());
        assert!(window.find("theme-select").visible());
        assert!(window.try_find("light-theme-select").is_none());
        GlobalSettings::update(cx, |settings| settings.appearance.follow_system = true);
        board.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        assert!(window.try_find("theme-select").is_none());
        assert!(window.find("light-theme-select").visible());
        assert!(window.find("dark-theme-select").visible());
        window.click("light-theme-select", cx);
        window.render_frame(cx);
        assert!(
            board
                .read(cx)
                .settings_editor
                .theme
                .select(super::ThemeTarget::Light)
                .focus_handle(cx)
                .contains_focused(window, cx)
        );
        window.press("down", cx);
        window.render_frame(cx);
        window.press("escape", cx);
        assert_eq!(board.read(cx).active_panel, ActivePanel::Settings);
        assert_eq!(
            GlobalSettings::read(cx, |s| s.appearance.light_theme.clone()),
            crate::gui::theme::ThemeId::new("ropy-light")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_appearance_refresh_restores_selected_palette_and_opacity(cx: &mut TestAppContext) {
    use crate::gui::{
        app,
        theme::{ThemeId, ThemeMode},
        utils::surface_with_opacity,
    };

    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        for following in [false, true] {
            GlobalSettings::update(cx, |settings| {
                settings.appearance.follow_system = following;
                settings.appearance.light_theme = ThemeId::new("nord-light");
                settings.theme = ThemeId::new("everforest-night");
            });
            app::set_app_theme(window, cx, &ThemeId::new("everforest-night"), 65);
            board.update(cx, |board, cx| {
                board.settings_editor.window_opacity_percent = 65;
                board
                    .settings_editor
                    .theme
                    .update_system_mode(ThemeMode::Dark);
                board.refresh_system_appearance(window, cx);
            });
            let expected_color = if following { 0x00e3_e7ee } else { 0x0023_2a2e };
            let expected = surface_with_opacity(gpui_kit::rgb(expected_color).into(), 65);
            assert_eq!(gpui_kit::component::Theme::global(cx).background, expected);
            assert_eq!(
                gpui_kit::base::Theme::global(cx).tokens.colors.background,
                expected
            );
            assert_eq!(
                GlobalSettings::read(cx, |s| s.theme.code().to_owned()),
                "everforest-night"
            );
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_appearance_recovery_rejects_switch_and_theme_without_changing_palette(
    cx: &mut TestAppContext,
) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update(|cx| cx.set_global(GlobalSettings::new(Settings::recovery_defaults())));
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| board.open_settings_panel(window, cx));
        window.render_frame(cx);
        let background = gpui_kit::component::Theme::global(cx).background;
        window.click("follow-system-toggle", cx);
        board.update(cx, |board, cx| {
            board.save_selected_theme(
                super::ThemeTarget::Fixed,
                &crate::gui::theme::ThemeId::new("ropy-dark"),
                window,
                cx,
            );
        });
        assert!(!GlobalSettings::read(cx, |s| s.appearance.follow_system));
        assert_eq!(
            GlobalSettings::read(cx, |s| s.theme.clone()),
            crate::gui::theme::ThemeId::new("ropy-light")
        );
        assert_eq!(
            gpui_kit::component::Theme::global(cx).background,
            background
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_clear_dialog_reactivation_keeps_keyboard_off_background_record(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1), record(2)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.open_clear_confirm(ClearConfirmAction::AllHistory, window, cx);
        });
        window.render_frame(cx);
        let dialog_focus = window.focused(cx).expect("clear dialog focus");
        board.update(cx, |board, cx| {
            board.clear_search(window, cx);
            board.on_active_action(&super::Active, window, cx);
        });
        window.render_frame(cx);
        assert_eq!(window.focused(cx), Some(dialog_focus));
        assert!(board.read(cx).ui_state.clear_confirm_visible());
        window.press("shift-enter", cx);
        window.press("down", cx);
        assert_eq!(board.read(cx).selected_index, 0);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(rx.try_recv().is_err());
}

#[gpui_kit::test]
fn test_delete_dialog_reactivation_preserves_escape_and_search_focus(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            window.focus(&board.search_input.focus_handle(cx), cx);
            board.request_delete_record(1, window, cx);
        });
        window.render_frame(cx);
        assert!(
            !board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
        let dialog_focus = window.focused(cx).expect("delete dialog focus");
        board.update(cx, |board, cx| {
            board.clear_search(window, cx);
            board.on_active_action(&super::Active, window, cx);
        });
        window.render_frame(cx);
        assert_eq!(window.focused(cx), Some(dialog_focus));
        window.input("d", cx);
        assert!(board.read(cx).ui_state.delete_confirm_visible());
        assert_eq!(board.read(cx).pending_delete_id, Some(1));
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(!window.has_active_dialog(cx));
        assert!(!board.read(cx).ui_state.delete_confirm_visible());
        assert!(
            board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_refresh_notification_preserves_pending_storage_limit_trim(cx: &TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    for value in 0..11 {
        repo.save_text(value.to_string()).unwrap();
    }
    let (_, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        GlobalSettings::update(cx, |settings| {
            settings.storage.max_history_records = 10;
            settings.storage.max_storage_records = 10;
        });
        board.update(cx, |board, cx| {
            board.refresh_history(cx, true);
            board.refresh_records_from_repository(cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(
        repo.count().unwrap(),
        10,
        "notification must not downgrade a requested immediate trim to buffered cleanup"
    );
}

#[gpui_kit::test]
fn test_refresh_settings_recovery_preserves_history_until_repaired(cx: &TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    for value in 0..231 {
        repo.save_text(value.to_string()).unwrap();
    }
    let (_, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        cx.set_global(GlobalSettings::new(Settings::recovery_defaults()));
        board.update(cx, |board, cx| board.refresh_records_from_repository(cx));
    });
    cx.run_until_parked();
    assert_eq!(
        repo.count().unwrap(),
        231,
        "recovery defaults must not delete history"
    );
    cx.update(|cx| {
        assert!(!crate::utils::read_or_recover(&board.read(cx).records).is_empty());
        board.update(cx, |board, cx| board.refresh_history(cx, true));
    });
    cx.run_until_parked();
    assert_eq!(
        repo.count().unwrap(),
        231,
        "explicit trims must also respect recovery"
    );
    cx.update(|cx| {
        cx.set_global(GlobalSettings::new(Settings::default()));
        board.update(cx, |board, cx| board.refresh_records_from_repository(cx));
    });
    cx.run_until_parked();
    assert_eq!(
        repo.count().unwrap(),
        200,
        "valid settings restore normal retention"
    );
}

#[gpui_kit::test]
#[expect(
    clippy::future_not_send,
    reason = "GPUI test contexts stay on the UI thread"
)]
async fn test_copy_confirmation_waits_for_writer_and_reports_failure(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    let CopyRequest::Text {
        completion: Some(completion),
        ..
    } = rx.recv().await.unwrap()
    else {
        unreachable!("copy confirmation must request native write completion")
    };
    cx.run_until_parked();
    cx.update(|cx| assert!(board.read(cx).copy_in_progress));
    completion
        .try_send(Err(ClipboardWriteError::Clipboard(
            "injected failure".into(),
        )))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(!board.read(cx).copy_in_progress);
        assert_eq!(
            window.notifications(cx).len(),
            1,
            "write failure must be visible"
        );
        window.render_frame(cx);
        assert!(window.find("settings-button").visible());
        window.press("enter", cx);
    })
    .unwrap();
    let CopyRequest::Text {
        completion: Some(completion),
        ..
    } = rx.recv().await.unwrap()
    else {
        unreachable!()
    };
    completion.try_send(Ok(())).unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(!board.read(cx).copy_in_progress));
}

#[gpui_kit::test]
fn test_refresh_clear_while_pending_does_not_restore_deleted_history(cx: &TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    repo.save_text("clear me".into()).unwrap();
    let (_, board, _) = open_board(cx, repo.get_display_records(100).unwrap());
    cx.update(|cx| {
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        board.update(cx, |board, cx| {
            board.refresh_records_from_repository(cx);
            board.clear_history(cx);
        });
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(crate::utils::read_or_recover(&board.read(cx).records).is_empty()));
    assert_eq!(repo.count().unwrap(), 0);
}

#[gpui_kit::test]
fn test_refresh_newer_history_limit_replaces_older_request(cx: &TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    for value in ["one", "two", "three"] {
        repo.save_text(value.into()).unwrap();
    }
    let (_, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        board.update(cx, |board, cx| {
            board.refresh_records_from_repository(cx);
            GlobalSettings::update(cx, |settings| settings.storage.max_history_records = 1);
            board.refresh_records_from_repository(cx);
        });
    });
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            crate::utils::read_or_recover(&board.read(cx).records).len(),
            1
        );
    });
}

#[gpui_kit::test]
fn test_refresh_runs_in_background_and_uses_current_filter(cx: &TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    repo.save_text("new text".into()).unwrap();
    let (_, board, _) = open_board(cx, vec![]);
    cx.update(|cx| {
        cx.set_global(GlobalRepository::new(Some(repo.clone())));
        board.update(cx, |board, cx| {
            board.refresh_records_from_repository(cx);
            assert!(
                board.filtered_record_indices.is_empty(),
                "refresh must return before database I/O"
            );
            board.toggle_content_filter(super::ContentFilter::Image);
            board.sync_filtered_records(cx);
        });
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let board = board.read(cx);
        assert_eq!(crate::utils::read_or_recover(&board.records).len(), 1);
        assert!(
            board.filtered_record_indices.is_empty(),
            "completion must preserve the current filter"
        );
    });
}

#[gpui_kit::test]
fn test_refresh_new_record_preserves_selected_identity(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().expect("tempdir");
    let repo = Arc::new(
        ClipboardRepository::init(
            &dir.path().join("db.redb"),
            dir.path().join("images"),
            crate::repository::backend::redb::redb_backend_factory,
        )
        .unwrap(),
    );
    let original = repo.save_text("original selection".into()).unwrap();
    let (handle, board, _) = open_board(cx, repo.get_display_records(100).unwrap());
    cx.update(|cx| cx.set_global(GlobalRepository::new(Some(repo.clone()))));
    repo.save_text("new clipboard event".into()).unwrap();
    cx.update(|cx| {
        board.update(cx, |board, cx| {
            board.refresh_records_from_repository(cx);
            assert_eq!(
                board.filtered_record_id_at(board.selected_index),
                Some(original.id)
            );
        });
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let board = board.read(cx);
        assert_eq!(crate::utils::read_or_recover(&board.records).len(), 2);
        assert_eq!(
            board.filtered_record_id_at(board.selected_index),
            Some(original.id)
        );
    });
    // Deleting a different record must not move the surviving selection.
    cx.update_window(handle, |_, _, cx| {
        board.update(cx, |board, cx| {
            let other = board.filtered_record_id_at(0).unwrap();
            board.delete_record(other, cx);
            board.reveal_selected_record();
            assert_eq!(
                board.filtered_record_id_at(board.selected_index),
                Some(original.id)
            );
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let board = board.read(cx);
        assert_eq!(crate::utils::read_or_recover(&board.records).len(), 1);
        assert_eq!(
            board.filtered_record_id_at(board.selected_index),
            Some(original.id)
        );
    });
}

#[gpui_kit::test]
fn test_refresh_removed_selection_does_not_reuse_backing_index(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::open(&dir.path().join("db.redb"), dir.path().join("images")).unwrap(),
    );
    let fallback = repo.save_text("keep oldest".into()).unwrap();
    let selected = repo.save_text("keep selected".into()).unwrap();
    repo.save_text("keep newest".into()).unwrap();
    repo.save_text("excluded".into()).unwrap();
    let (handle, board, _) = open_board(cx, repo.get_display_records(100).unwrap());
    cx.update(|cx| cx.set_global(GlobalRepository::new(Some(repo.clone()))));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("/", cx);
        window.input("keep", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
        window.press("down", cx);
        let view = board.read(cx);
        assert_eq!(
            view.filtered_record_id_at(view.selected_index),
            Some(selected.id)
        );
    })
    .unwrap();
    repo.delete(selected.id).unwrap();
    repo.save_text("excluded latest".into()).unwrap();
    cx.update(|cx| board.update(cx, |board, cx| board.refresh_records_from_repository(cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        let view = board.read(cx);
        assert_eq!(view.filtered_record_len(), 2);
        assert_eq!(
            view.filtered_record_id_at(view.selected_index),
            Some(fallback.id)
        );
    });
}

#[gpui_kit::test]
fn test_open_settings_panel_reveals_opacity_slider_on_next_frame(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.open_settings_panel(window, cx);
            assert!(
                !board
                    .settings_editor
                    .panel_state
                    .window_opacity_slider_visible
            );
        });
        assert!(window.simulate_next_frame(cx) > 0);
        assert!(
            board
                .read(cx)
                .settings_editor
                .panel_state
                .window_opacity_slider_visible
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_close_settings_before_next_frame_does_not_reveal_opacity_slider(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.open_settings_panel(window, cx);
            board.on_hide_action(&super::Hide, window, cx);
        });
        assert!(window.simulate_next_frame(cx) > 0);
        assert_eq!(board.read(cx).active_panel, ActivePanel::ClipboardList);
        assert!(
            !board
                .read(cx)
                .settings_editor
                .panel_state
                .window_opacity_slider_visible
        );
    })
    .unwrap();
}

#[gpui_kit::test]
#[expect(
    clippy::future_not_send,
    reason = "GPUI test contexts stay on the UI thread"
)]
async fn test_immediate_paste_pending_writer_keeps_ui_responsive(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.confirm_mode = ConfirmMode::PasteImmediately;
            board.confirm_record(window, cx, 0);
            assert!(board.copy_in_progress);
        });
    })
    .unwrap();
    let request = rx.recv().await.unwrap();
    let CopyRequest::Text {
        completion: Some(completion),
        ..
    } = request
    else {
        unreachable!()
    };
    // Dispatch another real UI event while the writer has not completed.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input("/", cx);
        assert!(
            board
                .read(cx)
                .search_input
                .focus_handle(cx)
                .is_focused(window)
        );
        board.update(cx, |board, cx| board.confirm_record(window, cx, 0));
    })
    .unwrap();
    assert!(
        rx.try_recv().is_err(),
        "duplicate confirmation queued a second write"
    );
    completion
        .try_send(Err(ClipboardWriteError::EmptyFileList))
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(!board.read(cx).copy_in_progress));
}

#[gpui_kit::test]
#[expect(
    clippy::future_not_send,
    reason = "GPUI test contexts stay on the UI thread"
)]
async fn test_immediate_paste_timeout_rejects_late_completion(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.confirm_mode = ConfirmMode::PasteImmediately;
            board.confirm_record(window, cx, 0);
        });
    })
    .unwrap();
    let CopyRequest::Text {
        completion: Some(completion),
        ..
    } = rx.recv().await.unwrap()
    else {
        unreachable!()
    };
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(499));
    cx.run_until_parked();
    cx.update(|cx| assert!(board.read(cx).copy_in_progress));
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    cx.update(|cx| assert!(!board.read(cx).copy_in_progress));
    assert!(
        completion.try_send(Ok(())).is_err(),
        "timed-out operation still accepts a paste result"
    );
}

#[gpui_kit::test]
fn test_delete_dialog_confirm_button_deletes_only_target(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let repo = Arc::new(
        ClipboardRepository::init(
            &dir.path().join("db.redb"),
            dir.path().join("images"),
            crate::repository::backend::redb::redb_backend_factory,
        )
        .unwrap(),
    );
    let target = repo.save_text("delete this".into()).unwrap();
    repo.toggle_pin(target.id).unwrap();
    let other = repo.save_text("keep this".into()).unwrap();
    let (handle, board, _) = open_board(cx, repo.get_display_records(100).unwrap());
    cx.update(|cx| cx.set_global(GlobalRepository::new(Some(repo.clone()))));
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.request_delete_record(target.id, window, cx);
        });
        window.render_frame(cx);
        for _ in 0..4 {
            window.press("tab", cx);
            assert!(
                !board
                    .read(cx)
                    .search_input
                    .focus_handle(cx)
                    .is_focused(window)
            );
        }
        let button = window.find("ok").bounds();
        assert!(button.right() <= window.viewport_size().width);
        assert!(button.bottom() <= window.viewport_size().height);
        window.click("ok", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(repo.get_by_id(target.id).unwrap().is_none());
    assert!(repo.get_by_id(other.id).unwrap().is_some());
    cx.update(|cx| assert!(!board.read(cx).ui_state.delete_confirm_visible()));
}

#[gpui_kit::test]
fn test_update_restart_failure_keeps_retry_action_available(cx: &mut TestAppContext) {
    use crate::updater::{errors::UpdateFailure, models::UpdateStatus};
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.active_panel = ActivePanel::About;
            board.update_manager.status = UpdateStatus::ReadyToRestart;
            cx.notify();
        });
        window.render_frame(cx);
        window.click("update-restart-button", cx);
        assert_eq!(
            board.read(cx).update_manager.status,
            UpdateStatus::Restarting
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            board.read(cx).update_manager.status,
            UpdateStatus::Error(UpdateFailure::Restart)
        );
        assert!(board.read(cx).update_manager.restart_child.is_none());
        assert!(window.find("update-restart-button").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_update_managed_installation_never_offers_download(cx: &mut TestAppContext) {
    use crate::updater::models::{ReleaseInfo, UpdateStatus};
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.active_panel = ActivePanel::About;
            board.update_manager.managed = true;
            board.update_manager.status = UpdateStatus::Available(ReleaseInfo {
                version: "9.0.0".into(),
                release_notes: String::new(),
                download_url: "https://example.invalid/archive".into(),
                checksum_url: String::new(),
                asset_size: 0,
            });
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("update-download-button").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_startup_repository_failure_remains_visible_across_panels(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("repository-unavailable").visible());
        assert_eq!(
            window.find("repository-unavailable").label(),
            Some(t!("repository_unavailable").as_ref())
        );
        board.update(cx, |board, cx| {
            board.active_panel = ActivePanel::Settings;
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.find("repository-unavailable").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_startup_settings_failure_remains_visible_and_rejects_updates(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![]);
    cx.update(|cx| cx.set_global(GlobalSettings::new(Settings::recovery_defaults())));
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.active_panel = ActivePanel::Settings;
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.find("settings-recovery").visible());
        window.click("confirm-mode-toggle", cx);
        assert_eq!(
            GlobalSettings::read(cx, |settings| settings.confirm.mode),
            ConfirmMode::CopyToClipboard
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_startup_ready_hides_recovery_alerts(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().expect("tempdir");
    let repo = Arc::new(
        ClipboardRepository::init(
            &directory.path().join("clipboard.redb"),
            directory.path().join("images"),
            crate::repository::backend::redb::redb_backend_factory,
        )
        .expect("repository"),
    );
    let (handle, _, _) = open_board(cx, vec![]);
    cx.update(|cx| cx.set_global(GlobalRepository::new(Some(repo))));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("repository-unavailable").is_none());
        assert!(window.try_find("settings-recovery").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_header_buttons_pointer_and_keyboard_open_corresponding_panel(cx: &mut TestAppContext) {
    let (handle, board, copies) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        for (button, panel, back_button) in [
            ("help-button", ActivePanel::Help, "help-back-button"),
            ("about-button", ActivePanel::About, "back-button"),
            ("settings-button", ActivePanel::Settings, "cancel-button"),
        ] {
            board.update(cx, |board, cx| {
                board.active_panel = ActivePanel::ClipboardList;
                cx.notify();
            });
            window.render_frame(cx);
            for activation in ["click", "enter", "space"] {
                if activation == "click" {
                    window.click(button, cx);
                } else {
                    focus_button(window, cx, button);
                    window.press(activation, cx);
                }
                assert_eq!(board.read(cx).active_panel, panel);
                window.click(back_button, cx);
                assert_eq!(board.read(cx).active_panel, ActivePanel::ClipboardList);
            }
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert!(copies.is_empty());
}

#[gpui_kit::test]
fn test_internal_focus_change_does_not_hide_active_popup(cx: &mut TestAppContext) {
    let (handle, board, _) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, _| board.pinned = false);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    let generation = cx.read(|cx| board.read(cx).copy_generation);
    cx.update_window(handle, |_, window, cx| {
        let another_control = cx.focus_handle();
        window.focus(&another_control, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.read(|cx| assert_eq!(board.read(cx).copy_generation, generation));
}

#[gpui_kit::test]
#[expect(
    clippy::future_not_send,
    reason = "GPUI test contexts stay on the UI thread"
)]
async fn test_copy_completion_from_closed_window_preserves_new_request(cx: &mut TestAppContext) {
    let (old_handle, board, rx) = open_board(cx, vec![record(1)]);
    cx.update_window(old_handle, |_, window, cx| {
        board.update(cx, |board, cx| board.confirm_record(window, cx, 0));
    })
    .unwrap();
    let CopyRequest::Text {
        completion: Some(old_done),
        ..
    } = rx.recv().await.unwrap()
    else {
        unreachable!("copy must request writer acknowledgement")
    };

    cx.update_window(old_handle, |_, window, _| window.remove_window())
        .unwrap();
    let new_handle = cx
        .update(|cx| crate::gui::app::reopen_window(cx, board.clone()))
        .await
        .unwrap();
    cx.update_window(new_handle.into(), |_, window, cx| {
        board.update(cx, |board, cx| board.confirm_record(window, cx, 0));
    })
    .unwrap();
    let CopyRequest::Text {
        completion: Some(new_done),
        ..
    } = rx.recv().await.unwrap()
    else {
        unreachable!("copy must request writer acknowledgement")
    };

    old_done.try_send(Ok(())).unwrap();
    cx.run_until_parked();
    cx.update_window(new_handle.into(), |_, window, cx| {
        assert!(board.read(cx).copy_in_progress);
        assert!(window.notifications(cx).is_empty());
        board.update(cx, |board, cx| board.confirm_record(window, cx, 0));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        rx.try_recv().is_err(),
        "stale completion admitted a third copy"
    );

    new_done.try_send(Ok(())).unwrap();
    cx.run_until_parked();
    cx.read(|cx| assert!(!board.read(cx).copy_in_progress));
}

#[gpui_kit::test]
#[expect(
    clippy::future_not_send,
    reason = "GPUI test contexts stay on the UI thread"
)]
async fn test_copy_reactivation_allows_retry_before_previous_writer_finishes(
    cx: &mut TestAppContext,
) {
    let (handle, board, rx) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| board.confirm_record(window, cx, 0));
    })
    .unwrap();
    let old_request = rx.recv().await.unwrap();

    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.on_hide_action(&super::Hide, window, cx);
            board.on_active_action(&super::Active, window, cx);
            assert!(
                !board.copy_in_progress,
                "dismissed work still blocks the board"
            );
            board.confirm_record(window, cx, 0);
        });
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        rx.try_recv().is_ok(),
        "reactivated board did not queue the retry"
    );
    drop(old_request);
}

#[gpui_kit::test]
fn test_native_activation_initializes_hidden_board(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_global(GlobalSettings::new(Settings::default()));
        cx.set_global(GlobalRepository::new(None));
    });
    let (copy_tx, _copy_rx) = async_channel::unbounded();
    let handle = crate::gui::app::wait_for_test_window(cx, |cx| {
        crate::gui::create_window(
            cx,
            Arc::new(RwLock::new(vec![record(1)])),
            Arc::new(Mutex::new(CopyTracker::default())),
            copy_tx,
        )
    })
    .unwrap();
    cx.update_window(handle.into(), |root, window, cx| {
        let board = root.downcast::<gpui_kit::component::Root>().unwrap();
        let board = board
            .read(cx)
            .view()
            .clone()
            .downcast::<RopyBoard>()
            .unwrap();
        assert!(!board.read(cx).activated, "startup must stay inactive");
        window.render_frame(cx);
        assert!(window.try_find("settings-button").is_none());
        // The platform activation callback also runs when another process
        // restores the existing native window, without dispatching Active.
        window.activate_window();
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |root, window, cx| {
        let root = root.downcast::<gpui_kit::component::Root>().unwrap();
        let board = root
            .read(cx)
            .view()
            .clone()
            .downcast::<RopyBoard>()
            .unwrap();
        assert!(board.read(cx).activated);
        window.render_frame(cx);
        assert!(window.find("settings-button").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn test_copy_invalidated_during_preparation_never_reaches_writer(cx: &mut TestAppContext) {
    let (handle, board, rx) = open_board(cx, vec![record(1)]);
    cx.update_window(handle, |_, window, cx| {
        board.update(cx, |board, cx| {
            board.confirm_record(window, cx, 0);
            assert!(rx.is_empty(), "preparation must still be pending");
            board.on_hide_action(&super::Hide, window, cx);
            board.on_active_action(&super::Active, window, cx);
            crate::utils::write_or_recover(&board.records)[0].content = "new selection".into();
            board.confirm_record(window, cx, 0);
        });
    })
    .unwrap();
    cx.run_until_parked();

    let requests: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert_eq!(
        requests.len(),
        1,
        "cancelled preparation reached the writer"
    );
    assert!(matches!(&requests[0], CopyRequest::Text { text, .. } if text == "new selection"));
}
