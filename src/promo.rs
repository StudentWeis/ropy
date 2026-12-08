//! Isolated, deterministic renders of the production board for documentation.

use std::{
    cell::RefCell,
    ffi::OsString,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex, RwLock},
};

use chrono::{Local, TimeZone};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, ImgResourceLoader, IntoElement, Render, Resource,
    Window, WindowBounds, WindowKind, WindowOptions, div,
    prelude::{InteractiveElement, ParentElement, Styled},
};
use image::{Rgba, RgbaImage};
use rust_i18n::t;
use thiserror::Error;

use crate::{
    clipboard::CopyTracker,
    config::{LayoutMode, Settings, language_id::Language},
    gui::{
        Assets, app::set_app_theme, board::RopyBoard, repository::GlobalRepository,
        settings::GlobalSettings, theme::ThemeId,
    },
    repository::{ClipboardRecord, ClipboardRepository, ContentType, errors::RepositoryError},
};

const GAP: u32 = 12;
const DECORATION_PADDING: u32 = 16;
const SHADOW_OFFSET: u32 = 4;
const SHADOW_BLUR: f32 = 4.0;

#[derive(Debug)]
pub(crate) enum PromoCommand {
    Capture {
        theme: ThemeId,
        language: Language,
        ready: PathBuf,
        preview: bool,
    },
    Compose {
        output: PathBuf,
        inputs: [PathBuf; 4],
    },
}

#[derive(Debug, Error)]
pub(crate) enum PromoError {
    #[error("usage: --promo THEME LOCALE READY_FILE | --compose-promo OUTPUT PNG PNG PNG PNG")]
    Arguments,
    #[error("unknown promotional theme or locale")]
    UnknownPreset,
    #[error("promotional capture I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("promotional image failed: {0}")]
    Image(#[from] image::ImageError),
    #[error("four nonblank, equally sized screenshots are required")]
    InvalidScreenshots,
    #[error("failed to create promotional window: {0}")]
    Window(String),
    #[error("failed to load promotional logo: {0}")]
    Logo(String),
    #[error("could not resolve the fixed demonstration date in the local timezone")]
    Timestamp,
    #[error("failed to initialize promotional storage: {0}")]
    Repository(#[from] RepositoryError),
}

impl PromoCommand {
    pub(crate) fn parse(args: &[OsString]) -> Result<Option<Self>, PromoError> {
        match args.first().and_then(|arg| arg.to_str()) {
            Some(mode @ ("--promo" | "--promo-preview")) => {
                let [_, theme, language, ready] = args else {
                    return Err(PromoError::Arguments);
                };
                let theme = ThemeId::new(theme.to_str().ok_or(PromoError::Arguments)?);
                let language = Language::new(language.to_str().ok_or(PromoError::Arguments)?);
                if !crate::gui::theme::available_themes().contains(&theme)
                    || !crate::gui::settings::available_languages().contains(&language)
                {
                    return Err(PromoError::UnknownPreset);
                }
                Ok(Some(Self::Capture {
                    theme,
                    language,
                    ready: ready.into(),
                    preview: mode == "--promo-preview",
                }))
            }
            Some("--compose-promo") => {
                let [_, output, a, b, c, d] = args else {
                    return Err(PromoError::Arguments);
                };
                Ok(Some(Self::Compose {
                    output: output.into(),
                    inputs: [a.into(), b.into(), c.into(), d.into()],
                }))
            }
            _ => Ok(None),
        }
    }

    pub(crate) fn run(self) -> Result<(), PromoError> {
        match self {
            Self::Capture {
                theme,
                language,
                ready,
                preview,
            } => capture(theme, language, ready, preview),
            Self::Compose { output, inputs } => compose(&output, &inputs),
        }
    }
}

fn demo_settings(theme: ThemeId, language: Language) -> Settings {
    let mut settings = Settings::default();
    settings.theme = theme;
    settings.language = language;
    settings.layout.mode = LayoutMode::List;
    settings.window.opacity_percent = 100;
    settings.autostart.enabled = false;
    settings.update.auto_check = false;
    settings.preview.hover_preview_enabled = false;
    settings.preview.space_preview_enabled = false;
    settings
}

fn demo_records(logo: &Path, language: &Language) -> Result<Vec<ClipboardRecord>, PromoError> {
    // A local wall-clock value keeps the displayed date identical in every timezone.
    let created_at = Local
        .with_ymd_and_hms(2026, 4, 2, 13, 23, 14)
        .earliest()
        .ok_or(PromoError::Timestamp)?;
    Ok([
        (
            t!("promo_name", locale = language.code()).into_owned(),
            ContentType::Text,
        ),
        (
            t!("promo_description", locale = language.code()).into_owned(),
            ContentType::Text,
        ),
        (
            t!("promo_code", locale = language.code()).into_owned(),
            ContentType::Text,
        ),
        (logo.to_string_lossy().into_owned(), ContentType::Image),
    ]
    .into_iter()
    .zip(0u32..)
    .map(|((content, content_type), ix)| {
        ClipboardRecord::new(
            u64::from(ix) + 1,
            content,
            created_at - chrono::Duration::seconds(i64::from(ix)),
            content_type,
        )
    })
    .collect())
}

struct PromoView {
    board: Entity<RopyBoard>,
}

impl Render for PromoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // Keep all main-window controls shielded, including in preview inspection
        // mode. Only transient selection and preview commands may pass through.
        div()
            .size_full()
            .relative()
            .capture_key_down(
                cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if GlobalSettings::read(cx, |s| s.preview.space_preview_enabled) {
                        // Native key events may reach capture before key binding
                        // dispatch; leave Space available to the preview action.
                        if event.keystroke.key == "space" {
                            return;
                        }
                        this.board.update(cx, |board, cx| {
                            use crate::gui::board::actions::Hide;
                            match event.keystroke.key.as_str() {
                                "escape" => board.on_hide_action(&Hide, window, cx),
                                "up" => {
                                    board.selected_index = board.selected_index.saturating_sub(1);
                                }
                                "down" => {
                                    board.selected_index = (board.selected_index + 1)
                                        .min(board.filtered_record_indices.len().saturating_sub(1));
                                }
                                _ => {}
                            }
                            board.reveal_selected_record();
                            cx.notify();
                        });
                    }
                    cx.stop_propagation();
                }),
            )
            .capture_key_up(
                cx.listener(|this, event: &gpui_kit::KeyUpEvent, window, cx| {
                    if GlobalSettings::read(cx, |s| s.preview.space_preview_enabled) {
                        this.board
                            .update(cx, |board, cx| board.on_key_up(event, window, cx));
                    }
                    cx.stop_propagation();
                }),
            )
            .child(self.board.clone())
            .child(
                div()
                    .id("promo-input-shield")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_any_mouse_down(cx.listener(|this, _, window, cx| {
                        let focus = this.board.read(cx).focus_handle.clone();
                        window.focus(&focus, cx);
                        cx.stop_propagation();
                    }))
                    .capture_any_mouse_up(|_, _, cx| cx.stop_propagation())
                    .on_scroll(|_, _, cx| cx.stop_propagation()),
            )
    }
}

type CaptureFailure = Rc<RefCell<Option<PromoError>>>;

fn signal_when_rendered(
    window: &mut Window,
    logo: Resource,
    ready: PathBuf,
    failure: CaptureFailure,
) {
    window.refresh();
    window.on_next_frame(move |window, cx| {
        match window.get_asset::<ImgResourceLoader>(&logo, cx) {
            Some(Ok(_)) => {
                window.refresh();
                window.on_next_frame(move |_, cx| {
                    if let Err(error) = std::fs::write(ready, std::process::id().to_string()) {
                        *failure.borrow_mut() = Some(error.into());
                        cx.quit();
                    }
                });
            }
            Some(Err(error)) => {
                *failure.borrow_mut() = Some(PromoError::Logo(error.to_string()));
                cx.quit();
            }
            None => signal_when_rendered(window, logo, ready, failure),
        }
    });
}

type PromoWindow = (gpui_kit::AnyWindowHandle, Entity<PromoView>);

fn open_promo_window(
    records: Vec<ClipboardRecord>,
    fixture: &Path,
    cx: &mut App,
) -> Result<gpui_kit::Task<gpui_kit::Result<PromoWindow>>, PromoError> {
    // The board needs a healthy repository even though its deterministic records
    // are supplied directly. All storage stays inside the capture's temporary
    // directory; never open the user's default repository here.
    let repository =
        ClipboardRepository::open(&fixture.join("clipboard.redb"), fixture.join("images"))?;
    cx.set_global(GlobalRepository::new(Some(Arc::new(repository))));
    // Only bind inspection: the shield must never expose history mutations.
    if GlobalSettings::read(cx, |s| s.preview.space_preview_enabled) {
        cx.bind_keys([gpui_kit::KeyBinding::new(
            "space",
            crate::gui::board::actions::PreviewSelection,
            Some("RopyHistory"),
        )]);
    }
    let bounds = Bounds::centered(None, crate::gui::default_window_size(), cx);
    Ok(gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            kind: WindowKind::PopUp,
            titlebar: None,
            show: true,
            focus: false,
            is_resizable: false,
            ..WindowOptions::default()
        },
        cx,
        move |window, cx| {
            window.set_window_title(crate::gui::app::MAIN_WINDOW_TITLE);
            let theme = GlobalSettings::read(cx, |s| s.theme.clone());
            set_app_theme(window, cx, &theme, 100);
            let (tx, rx) = async_channel::bounded(1);
            drop(rx);
            let board = cx.new(|cx| {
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
            });
            cx.new(|_| PromoView { board })
        },
    ))
}

fn capture(
    theme: ThemeId,
    language: Language,
    ready: PathBuf,
    preview: bool,
) -> Result<(), PromoError> {
    let fixture = tempfile::tempdir_in(
        ready
            .parent()
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| Path::new(".")),
    )?;
    // Keep the TempDir here until the event loop exits, not in its setup closure.
    let fixture_path = fixture.path().to_path_buf();
    let logo = fixture_path.join("logo.png");
    let asset = Assets::get("logo.png")
        .ok_or_else(|| PromoError::Logo("bundled logo is missing".into()))?;
    std::fs::write(&logo, asset.data)?;
    let mut settings = demo_settings(theme, language);
    settings.preview.space_preview_enabled = preview;
    let mut records = demo_records(&logo, &settings.language)?;
    if preview {
        records[0].content = std::iter::repeat_n(records[0].content.clone(), 1000)
            .collect::<Vec<_>>()
            .join("\n");
    }
    let failure = CaptureFailure::default();
    let failure_for_app = failure.clone();
    let platform = gpui_kit::platform::current_platform(false);
    #[cfg(target_os = "macos")]
    crate::gui::set_activation_policy_accessory(platform.as_ref());
    let application = gpui_kit::Application::with_platform(platform);
    application.with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        rust_i18n::set_locale(settings.language.code());
        cx.set_global(GlobalSettings::new(settings));
        let opening = open_promo_window(records, &fixture_path, cx);
        cx.spawn(async move |cx| {
            let result = match opening {
                Ok(task) => task
                    .await
                    .map_err(|error| PromoError::Window(error.to_string())),
                Err(error) => Err(error),
            };
            cx.update(|cx| match result {
                Ok((handle, _)) => {
                    let _ = handle.update(cx, |_, window, cx| {
                        window.activate_window();
                        cx.activate(true);
                        window.refresh();
                        signal_when_rendered(
                            window,
                            Resource::Path(logo.into()),
                            ready,
                            failure_for_app,
                        );
                    });
                }
                Err(error) => {
                    *failure_for_app.borrow_mut() = Some(error);
                    cx.quit();
                }
            });
        })
        .detach();
    });
    failure.take().map_or(Ok(()), Err)
}

fn compose(output: &Path, inputs: &[PathBuf; 4]) -> Result<(), PromoError> {
    let images = inputs
        .iter()
        .map(|path| image::open(path).map(image::DynamicImage::into_rgba8))
        .collect::<Result<Vec<_>, _>>()?;
    let (width, height) = images[0].dimensions();
    if width == 0
        || height == 0
        || images.iter().any(|image| {
            image.dimensions() != (width, height)
                || image.pixels().all(|pixel| pixel == image.get_pixel(0, 0))
        })
    {
        return Err(PromoError::InvalidScreenshots);
    }
    let tile_width = width
        .checked_add(DECORATION_PADDING * 2)
        .ok_or(PromoError::InvalidScreenshots)?;
    let tile_height = height
        .checked_add(DECORATION_PADDING * 2)
        .ok_or(PromoError::InvalidScreenshots)?;
    let out_width = tile_width
        .checked_mul(2)
        .and_then(|v| v.checked_add(GAP * 3))
        .ok_or(PromoError::InvalidScreenshots)?;
    let out_height = tile_height
        .checked_mul(2)
        .and_then(|v| v.checked_add(GAP * 3))
        .ok_or(PromoError::InvalidScreenshots)?;
    let mut composite = RgbaImage::new(out_width, out_height);
    for (image, (x, y)) in images.iter().zip([
        (GAP, GAP),
        (tile_width + GAP * 2, GAP),
        (GAP, tile_height + GAP * 2),
        (tile_width + GAP * 2, tile_height + GAP * 2),
    ]) {
        let decorated = decorate_screenshot(image, tile_width, tile_height);
        image::imageops::overlay(&mut composite, &decorated, i64::from(x), i64::from(y));
    }
    composite.save(output)?;
    Ok(())
}

fn decorate_screenshot(image: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let mut shadow = RgbaImage::new(width, height);
    let mut border = RgbaImage::new(width, height);
    for (x, y, pixel) in image.enumerate_pixels() {
        let x = x + DECORATION_PADDING;
        let y = y + DECORATION_PADDING;
        shadow.put_pixel(x, y + SHADOW_OFFSET, Rgba([0, 0, 0, pixel[3] / 4]));
        // Dilate the alpha silhouette by one pixel so the border follows
        // rounded corners without painting a rectangle around transparent areas.
        let alpha = pixel[3].min(180);
        for by in y - 1..=y + 1 {
            for bx in x - 1..=x + 1 {
                let target = border.get_pixel_mut(bx, by);
                if alpha > target[3] {
                    *target = Rgba([110, 115, 125, alpha]);
                }
            }
        }
    }
    let mut decorated = image::imageops::blur(&shadow, SHADOW_BLUR);
    image::imageops::overlay(&mut decorated, &border, 0, 0);
    image::imageops::overlay(
        &mut decorated,
        image,
        i64::from(DECORATION_PADDING),
        i64::from(DECORATION_PADDING),
    );
    decorated
}

#[cfg(test)]
mod tests;
