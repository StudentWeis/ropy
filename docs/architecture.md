# Architecture

This reference explains the current source's package boundaries, data ownership and asynchronous lifecycles for contributors. It is not a proposal or a statement that every platform has passed GUI acceptance. Use [Testing](testing.md) to verify changes.

Ropy is a two-package Cargo workspace:

- The root `ropy` package owns the desktop executable, GPUI, native clipboard integration, resources, updater and packaging.
- `crates/ropy-core` owns history persistence, literal search and portable configuration. It has no GPUI, native clipboard, hotkey, tray or GTK dependency.

The root package is the default member, so existing `cargo run`, bundle paths and application version metadata still refer to the desktop application. Use `--workspace` for checks of both packages, or `-p ropy-core` for core-only work.

## Dependency direction

Core modules below live under `crates/ropy-core/src`; desktop modules live under `src`. Dependency arrows crossing the package boundary always point toward core.

```mermaid
flowchart TD
    App[app: startup and task scheduling] --> GUI[gui: views and GPUI adapters]
    App --> Clipboard[clipboard: native I/O and capture acknowledgement]
    App --> Repository[repository: history and payload persistence]
    App --> Config[config/settings and identifiers]
    GUI --> Repository
    GUI --> Search[search: pure record filtering]
    Search --> Repository
    GUI --> Config
    GUI --> Clipboard
    Clipboard --> Repository
```

The diagram shows application dependencies, not every third-party dependency. In particular, `repository` may use redb, image encoding, filesystem I/O, and serialization. Being independent of GPUI does not imply being free of I/O.

| Owner | Responsibility | Boundary |
| --- | --- | --- |
| `repository` | Records, ordering, favorites, indexes, hashes, file-list encoding, payload files and cleanup | No dependency on GPUI, clipboard I/O, configuration, or application utilities |
| `search` | Literal text matching, word boundaries and content/favorite filtering | Reads immutable records and returns source indices; no GUI state, database I/O or retained index |
| `config/settings.rs`, `config/*_id.rs` | TOML format, defaults, validation, recovery protection, theme and locale identifiers | No GUI context, bundled resource discovery, or translated labels |
| `clipboard` | OS clipboard reads/writes, format preference, capture deduplication and persistence acknowledgement | No GPUI context or executor; application schedules its work |
| `gui/repository.rs` | Optional shared repository exposed as a GPUI global | Wraps `Arc<ClipboardRepository>`; storage initialization failure remains representable |
| `gui/settings.rs` | GPUI global for live settings, localized labels and bundled language discovery | `GlobalSettings` wraps the serializable `Settings` value |
| `gui/theme.rs` | Discover bundled resources and resolve display names | Consume core identifiers through free functions |
| `app.rs` | Bootstrap, channels, task scheduling and UI notification wiring | Connects native I/O, persistence and GPUI |

Localization uses `rust-i18n` directly: `main.rs` embeds `assets/locales/*.toml` with English fallback; UI code calls `t!`. Startup and successful language changes set the shared rust-i18n locale used by both Ropy and GPUI Component. Language changes also refresh retained selector labels, input placeholders and native tray menus through the application-owned `TrayState`. Linux uses the KSNI D-Bus backend, whose worker threads are managed by `tray-icon`; no GTK event loop is required. Promo fixtures and translation tests pass an explicit locale so they do not change process-wide language state. Core retains only the serializable `Language` identifier and has no translation dependency.

`config/autostart.rs` remains a desktop adapter. The settings and identifier modules live in core; the desktop `config` module re-exports their types alongside the autostart adapter. Likewise, `utils` contains application facilities such as logging, lock recovery, file-manager launching and single-instance enforcement; it is not a core API.

## History and payload ownership

`ClipboardRepository` owns database operations and the associated storage paths. The existing operation lock continues to cover compound database/index updates and sidecar cleanup. redb and the in-memory test backend implement the existing storage seam; no additional repository abstraction is required.

`repository/assets.rs` owns image encoding, thumbnails and HTML/RTF file I/O. `repository/sidecar.rs` owns record-level removal and superseded-payload cleanup. Image capture receives the image directory from the initialized repository, rather than resolving a separate default path in the clipboard layer. Captures encode into a private `PendingImage` staging directory. Dropping a capture removes that directory after encoding, delivery or persistence failure. The repository installs the hash-named PNG and thumbnail under its operation lock before committing the record. A failed new-record commit removes those payloads; failed recopy commits preserve the existing record's referenced files.

Content hashing and file-list normalization/serialization belong to the repository's data contract. Both native capture and rendering use the repository exports, so the repository does not depend on a utility module that imports its own record types in return.

Keep these persistence contracts stable during structural changes:

- Content tags, hash algorithms, postcard field order and schema version.
- Existing database, image, thumbnail and rich-text paths and names.
- Pinned/favorite ordering and retention exemptions.
- Atomic payload writes, duplicate handling and cleanup after failures.

Time-index keys flip the timestamp sign bit before big-endian encoding, so byte ordering follows signed capture time across the Unix epoch. The ID lookup still stores the original signed timestamp. Startup transactionally repairs derived keys from the authoritative records, including indexes written by older clients. This index repair does not change the record schema or delete payloads; earlier clients can rebuild their own index encoding on downgrade.

A module move does not justify a schema migration. A format change needs its own compatibility design and tests.

Opening an empty database initializes its schema version. Version 2 uses the existing reset migration to version 3. A populated database with missing, malformed or unrecognized version metadata fails to open and retains its history, favorites and payloads. Restore a known-good database backup or use a client that supports the stored version.

Each redb database claims its configured image directory with a persistent `.ropy-database` marker before migration or capture. If another database owns that directory, open the second database with its own image directory. Existing records keep their stored paths. After a profile moves, recapturing an image can repair a missing canonical path when the repository previously recorded ownership of the old image directory and its hash-named payload is present in the relocated directory. Paths of unknown origin remain unchanged. Deleting or trimming an image record only removes the PNG and thumbnail inside the current database's image directory.

Repositories using the conventional `images` directory write rich text to its sibling `rich_text`. Repositories configured with a different image directory write new HTML and RTF under that directory's `rich_text` subdirectory. Stored paths remain authoritative for existing records. Clearing or migrating a database removes referenced payloads after the database clear commits. Single-record deletion, retention and rich-text replacement respect the same current and legacy directory bounds. Files outside those directories or not referenced by the record can belong to another repository and are left in place.

Keep the single-path file-list decoder until every supported database has migrated those records to JSON arrays. On macOS, keep the old LaunchAgent cleanup while users can upgrade directly from releases that installed it.

## Capture and task lifecycle

`prepare_clipboard_monitor` prepares two work units: an image-encoding future and a blocking native watcher closure. `app.rs` schedules them with the existing GPUI background executor. `write_clipboard` consumes the application's request channel and owns its long-lived native clipboard context. Clipboard modules do not choose an executor or receive an `App`.

This preserves the existing pipeline and channel policies:

1. Native capture selects a payload and starts a tracked copy attempt.
2. The image queue keeps the newest pending image; ordinary captures use the bounded persistence channel.
3. A capture is acknowledged only after repository persistence succeeds.
4. Dropping or evicting an unacknowledged attempt permits retry. Its generation prevents an older failure from clearing a newer attempt.
5. Successful persistence sends a coalescible UI refresh notification. If the native capture stream closes, the board shows a persistent warning without disabling reads from history.
6. Clipboard write completion is reported through the existing completion channel before either confirmation mode hides the popup or synthesizes paste. Failure, disconnection or timeout keeps the popup open and shows a localized notification; stale completions cannot affect a dismissed or reopened board.

Native watcher and clipboard writer tasks retain their application-lifetime ownership and executor placement. Background history work does not introduce a new shutdown protocol. A shutdown redesign must account for the blocking native watcher and in-flight writes separately.

History cleanup and display queries run on the background executor. The initial board starts empty and requests history through the same refresh path. The repository returns records and live favorites in one `DisplaySnapshot` under its operation lock. The board owns a request revision and accepts only the latest completion; clearing all history invalidates pending completions. Refresh jobs are serialized, and superseded jobs skip cleanup before starting. The board retains its task, cancels it when replaced or cleared, and releases it on teardown; in-flight synchronous database operations finish normally. Selection, scrolling and filters are read when applying the result, so interaction during I/O is preserved. Query failure preserves the previous coherent snapshot. Storage-limit edits request an immediate background trim; that requirement survives coalescing with ordinary refreshes. Other refreshes retain the existing buffered cleanup policy.

The repository is authoritative for persisted history. The board's shared record list is a presentation snapshot; selection, filters, scroll position and focus remain owned by the board. A failed refresh must not become a second history store.

History matching lives in the core `search` module. The board owns the query and options, calls the pure filter and applies display ordering and selection updates. The search benchmark calls that same filter directly; it excludes database access, sorting and rendering. See [Search benchmark and implementation](search-performance.md) for the preserved semantics and measured workloads.

Explicit history mutations (clear, delete, favorite and pin) also run on the background executor. The board owns one pending mutation, disables duplicate submissions and shows localized progress or failure feedback. Starting a mutation invalidates old refresh completions; refresh requests received during it retain any pending storage-limit trim. Completion requests a fresh snapshot even on failure, because ordinary-history cleanup can have committed some deletions. Clearing all history or deleting one record invalidates tracked captures only after storage succeeds. Clearing ordinary history also invalidates them on error: some deletions may already have committed, and queued captures must not undo them. Submitted writes finish independently of popup visibility, and their UI completion uses a weak board handle.

The masonry grid retains layout geometry keyed by the filtered snapshot identity, available width and rem size. Scroll frames reuse that geometry and construct only cards in the viewport plus overscan. One content extent preserves the full scroll range; keyboard navigation and selection reveal use model coordinates, including for cards that have no rendered element.

## Settings and presentation

Board commands are GPUI Actions in `gui/board/actions.rs`. Default shortcuts, including character aliases and numbered record selection, are registered in `gui/board/actions/shortcuts.rs`. The board supplies the `Ropy` context and adds `RopyHistory` only while the history panel is active without a confirmation dialog. Binding predicates let inputs and native selectors keep their editing and navigation keys. Search retains up/down result navigation, filter shortcuts, Enter to keep the query and return focus to the list, and Escape to clear the query and return focus to the list.

`Settings.keybindings.history` stores only user overrides as stable action IDs and key lists; core has no GPUI dependency. The GUI shortcut module owns those IDs, localized labels and groups alongside default bindings. It compiles overrides at startup and when a shortcut draft is applied. Missing entries inherit defaults, empty lists disable history bindings, and nonempty lists replace them. GPUI parses user keys fallibly; the adapter rejects unsupported keys, reserved window/focus controls and normalized conflicts before registering any history bindings. Invalid overrides pause all configurable history shortcuts and produce a localized persistent alert without substituting defaults. Settings recovery also skips history registration. Fixed search/window bindings remain available. `gui/board/shortcut_editor.rs` owns the page-local draft and recording state. Recording intercepts keystrokes before action dispatch. Apply validates the whole draft and persists a candidate settings snapshot before publishing it. Only then does it replace the catalog-owned history bindings in the current GPUI keymap, preserving component bindings registered since startup. Failed saves keep the old live settings and bindings. Closing/recreating a popup retains the draft; recording is canceled when focus is lost. There is no file watcher or second runtime keymap; see [History shortcuts](keybindings.md).

The help panel groups actions by purpose and reads their registered bindings from GPUI; it does not maintain another list of key names. Ordinary shortcuts that remain available only in search are labeled accordingly. Board commands have no separate key-down dispatcher. Preview key-up handling reads the preview action's binding and releases the preview even after focus or modifiers change. Settings hotkey recording remains a raw-event consumer because it captures keystrokes rather than executing board commands.

`Settings` is a plain serializable value. `GlobalSettings` is the GPUI-owned live snapshot; UI callers read it through a closure and mutate it through the adapter. The existing settings workflow still restores the previous value if saving fails. Recovery defaults also pause automatic history cleanup: their storage limits control display only and must not replace an unreadable user retention policy. The persistent recovery alert explains that saving and automatic cleanup are paused until the configuration is repaired and the application is restarted. Core validates storage limits and opacity. After loading, the desktop adapter validates the global activation shortcut with `global-hotkey` and restores the default for invalid values before native registration. The parser and its tests remain outside core. Recovery defaults still block saving after an invalid configuration load, so a broken user file is not overwritten by defaults.

`ThemeId` and `Language` own stable serialized codes. Theme aliases are normalized in the core identifier type. Resource enumeration and display names belong to `available_themes` with `ThemeCatalog`/`ThemeDefinition::name`, and to `available_languages` with `language_display_name`, in the presentation modules. Localized layout labels also belong to the GUI adapter. These entry points live in the desktop package so it does not need to define inherent methods on types owned by the core crate.

The settings adapter is a newtype rather than an implementation of GPUI's `Global` on the external `Settings` type. This keeps the boundary compatible with Rust's trait coherence rules.

## Public core API

The library exports [`config`](../crates/ropy-core/src/config.rs), [`repository`](../crates/ropy-core/src/repository.rs) and [`search`](../crates/ropy-core/src/search.rs). Internal index, cleanup and serialization implementation modules remain private. Serializable record and settings structs use `#[non_exhaustive]`; consumers construct records through `ClipboardRecord::new` and settings through `Default` or the loading APIs.

The existing generic storage seam is public because capture tests use its fault-injection backend. `backend::memory` is available only under core's `test` feature (or core unit tests); the desktop enables it through a dev-dependency. Normal desktop builds use redb without the in-memory backend. Repositories can be opened with explicit database/image paths, and settings can be loaded/saved at explicit paths, so consumers and integration tests need not touch user data.

## Verification

The maintained precheck formats, lints, tests and documents the entire workspace, and it validates resource contracts, Markdown links and the vendored skill snapshots. `scripts/check/check_core_dependencies.py` checks normal, build and dev dependency edges across all features and target platforms, rejecting desktop dependencies. CI also runs `cargo test --locked -p ropy-core --all-features` in a separate Linux job without installing desktop system libraries. The aggregate CI gate requires that job as well as the desktop checks.

`scripts/tests/test_architecture.py` retains a source-level check for module layering and clipboard scheduling, while the separate Cargo package prevents core from importing desktop application modules. Public API integration tests exercise real database reopen, rich-text persistence and settings recovery as an external consumer. Behavior tests live next to their owners. See [Testing](testing.md) for commands and test design.

## Build and release ownership

Both members inherit the same workspace lint policy and shared dependency versions. The private core library has its own internal version and disables cargo-release and cargo-dist participation. The version script explicitly selects `ropy`, as does macOS bundling. Root metadata, `build.rs`, assets and updater `CARGO_PKG_VERSION` therefore keep their application meaning.

`cargo test -p ropy-core` builds only core and its test dependency graph. Full workspace tests still build GPUI. Independent compilation is verified, but no end-to-end build-time or runtime performance improvement is claimed without a controlled before/after measurement.

## Lifecycle boundary

- Give long-lived native services explicit stop/completion ownership if restart or shutdown requirements need it.

The remaining native-service lifecycle change requires its own behavioral validation. Database initialization still runs synchronously; background history operations do not introduce a shutdown protocol.
