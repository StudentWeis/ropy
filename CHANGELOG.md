# Changelog

All notable changes to this project will be documented in this file.

## Unreleased

## [0.7.5] - 2026-12-12

### Improvements

- Check for updates under `weihyo/ropy` and use `weihyo/tap/ropy` for new Homebrew installations.

## [0.7.4] - 2026-12-06

### Improvements

- Detect Homebrew Cask installations from Caskroom bundle links instead of requiring an in-bundle marker.

## [0.7.3] - 2026-12-01

### 🚀 Features
- Focus history list on enter in search by @StudentWeis in [#392](https://github.com/StudentWeis/ropy/pull/392)

### 🐛 Bug Fixes
- Protect history data and report capture failures by @StudentWeis in [#388](https://github.com/StudentWeis/ropy/pull/388)

### ⚙️ Miscellaneous Tasks
- Treat clippy warnings as errors (#390) by @StudentWeis in [#390](https://github.com/StudentWeis/ropy/pull/390)

## [0.7.2] - 2026-11-28

### 🐛 Bug Fixes
- Preserve stored payloads and verify clipboard and release results by @StudentWeis in [#380](https://github.com/StudentWeis/ropy/pull/380)
- Preserve history payloads and correct update and repository checks by @StudentWeis in [#377](https://github.com/StudentWeis/ropy/pull/377)
- Select clipboard records on pointer movement by @StudentWeis in [#375](https://github.com/StudentWeis/ropy/pull/375)

### 💼 Other
- Limit debug information in development builds by @StudentWeis in [#385](https://github.com/StudentWeis/ropy/pull/385)

### 📚 Documentation
- Simplify installation instructions by @StudentWeis in [#370](https://github.com/StudentWeis/ropy/pull/370)

### ⚙️ Miscellaneous Tasks
- Upgrade hk configuration to v2.13.0 by @StudentWeis in [#382](https://github.com/StudentWeis/ropy/pull/382)
- Upgrade rust dependencies and preserve search input across panels by @StudentWeis in [#378](https://github.com/StudentWeis/ropy/pull/378)
- Upgrade gpui-kit to 0.10.0 by @StudentWeis in [#372](https://github.com/StudentWeis/ropy/pull/372)
- Automate AUR ropy-bin updates by @StudentWeis in [#368](https://github.com/StudentWeis/ropy/pull/368)

## [0.7.1] - 2026-11-15

### 🚀 Features
- Use native anchored preview popups on wayland (#347) by @StudentWeis in [#347](https://github.com/StudentWeis/ropy/pull/347)

### 🐛 Bug Fixes
- Harden startup recovery, record deletion and the Linux activation directory (#353) by @StudentWeis in [#353](https://github.com/StudentWeis/ropy/pull/353)

### 💼 Other
- Align hk config package and installed version (#357) by @StudentWeis in [#357](https://github.com/StudentWeis/ropy/pull/357)

### 🚜 Refactor
- Adopt gpui-kit components for hand-rolled surfaces (#362) by @StudentWeis in [#362](https://github.com/StudentWeis/ropy/pull/362)
- Add symlink checks and line-ending rules (#359) by @StudentWeis in [#359](https://github.com/StudentWeis/ropy/pull/359)
- Collapse rich-text sidecar rollback into DropGuard (#355) by @StudentWeis in [#355](https://github.com/StudentWeis/ropy/pull/355)

### 📚 Documentation
- Align contribution rules with repository checks by @StudentWeis in [#364](https://github.com/StudentWeis/ropy/pull/364)
- Clarify contribution stages and post-merge cleanup (#351) by @StudentWeis in [#351](https://github.com/StudentWeis/ropy/pull/351)
- Remove agentbay environment from gui e2e skill (#349) by @StudentWeis in [#349](https://github.com/StudentWeis/ropy/pull/349)

### ⚙️ Miscellaneous Tasks
- Update ropy-bin AUR recipe to 0.7.0 (#345) by @StudentWeis in [#345](https://github.com/StudentWeis/ropy/pull/345)

## [0.7.0] - 2026-11-13

### 🚀 Features
- Add compact native hold-to-preview window (#337) by @StudentWeis in [#337](https://github.com/StudentWeis/ropy/pull/337)
- Add ropy-bin AUR recipe (#322) by @StudentWeis in [#322](https://github.com/StudentWeis/ropy/pull/322)

### 🐛 Bug Fixes
- Resolve remaining audit findings (#341) by @StudentWeis in [#341](https://github.com/StudentWeis/ropy/pull/341)

### 💼 Other
- Align update compression and record size tradeoffs (#332) by @StudentWeis in [#332](https://github.com/StudentWeis/ropy/pull/332)

### 🚜 Refactor
- Upgrade rust to 1.100 and modernize stable idioms (#339) by @StudentWeis in [#339](https://github.com/StudentWeis/ropy/pull/339)
- Upgrade gpui-kit to 0.9.1 (#334) by @StudentWeis in [#334](https://github.com/StudentWeis/ropy/pull/334)

### 📚 Documentation
- Organize guides and customize project-doc skill (#336) by @StudentWeis in [#336](https://github.com/StudentWeis/ropy/pull/336)

## [0.6.2] - 2026-11-07

### 🐛 Bug Fixes
- Use native x11 focus for popup reactivation (#326) by @StudentWeis in [#326](https://github.com/StudentWeis/ropy/pull/326)
- Resolve repository audit findings (#324) by @StudentWeis in [#324](https://github.com/StudentWeis/ropy/pull/324)

### 🚜 Refactor
- Streamline features and upgrade windows libraries (#320) by @StudentWeis in [#320](https://github.com/StudentWeis/ropy/pull/320)

## [0.6.1] - 2026-11-03

### 🐛 Bug Fixes
- Remove duplicate idle update label on about page (#314) by @StudentWeis in [#314](https://github.com/StudentWeis/ropy/pull/314)
- Propagate history count failures (#309) by @StudentWeis in [#309](https://github.com/StudentWeis/ropy/pull/309)
- Center about page content (#307) by @StudentWeis in [#307](https://github.com/StudentWeis/ropy/pull/307)
- Resolve hotkey, file uri and updater audit findings (#305) by @StudentWeis in [#305](https://github.com/StudentWeis/ropy/pull/305)
- Preserve disabled hotkeys and confirmation focus (#303) by @StudentWeis in [#303](https://github.com/StudentWeis/ropy/pull/303)
- Preserve selection and reconcile automatic startup (#301) by @StudentWeis in [#301](https://github.com/StudentWeis/ropy/pull/301)
- Resolve repository audit findings (#299) by @StudentWeis in [#299](https://github.com/StudentWeis/ropy/pull/299)
- Add visible hover feedback to record actions (#297) by @StudentWeis in [#297](https://github.com/StudentWeis/ropy/pull/297)
- Address history ordering and update audit findings (#295) by @StudentWeis in [#295](https://github.com/StudentWeis/ropy/pull/295)
- Correct slider state, text previews, and test lifetimes (#289) by @StudentWeis in [#289](https://github.com/StudentWeis/ropy/pull/289)
- Keep history mutations responsive and virtualize grid (#287) by @StudentWeis in [#287](https://github.com/StudentWeis/ropy/pull/287)
- Preserve capture order and responsive desktop interactions (#283) by @StudentWeis in [#283](https://github.com/StudentWeis/ropy/pull/283)

### ⚡ Performance
- Benchmark and optimize history matching (#293) by @StudentWeis in [#293](https://github.com/StudentWeis/ropy/pull/293)

### ⚙️ Miscellaneous Tasks
- Upgrade gpui-kit to 0.9.0 (#316) by @StudentWeis in [#316](https://github.com/StudentWeis/ropy/pull/316)
- Upgrade gpui-kit to 0.8.0 (#285) by @StudentWeis in [#285](https://github.com/StudentWeis/ropy/pull/285)

## [0.6.0] - 2026-10-19

### 🚀 Features
- Toggle popup from the global hotkey (#279) by @StudentWeis in [#279](https://github.com/StudentWeis/ropy/pull/279)
- Add custom theme editing and previews (#275) by @StudentWeis in [#275](https://github.com/StudentWeis/ropy/pull/275)
- Show modified shortcuts and locate conflicts (#273) by @StudentWeis in [#273](https://github.com/StudentWeis/ropy/pull/273)
- Add history shortcut editor (#271) by @StudentWeis in [#271](https://github.com/StudentWeis/ropy/pull/271)
- Support configurable history shortcuts (#269) by @StudentWeis in [#269](https://github.com/StudentWeis/ropy/pull/269)
- Keep macos dock hidden throughout startup (#241) by @StudentWeis in [#241](https://github.com/StudentWeis/ropy/pull/241)
- Follow system appearance with paired themes (#236) by @StudentWeis in [#236](https://github.com/StudentWeis/ropy/pull/236)
- Support native wayland popup lifecycle (#234) by @StudentWeis in [#234](https://github.com/StudentWeis/ropy/pull/234)
- Support wayland sessions and hyprland shortcuts (#218) by @StudentWeis in [#218](https://github.com/StudentWeis/ropy/pull/218)
- Support self-hosted homebrew cask distribution (#221) by @StudentWeis in [#221](https://github.com/StudentWeis/ropy/pull/221)
- Add a minimal release benchmark baseline (#212) by @StudentWeis in [#212](https://github.com/StudentWeis/ropy/pull/212)

### 🐛 Bug Fixes
- Float hyprland popups before mapping (#277) by @StudentWeis in [#277](https://github.com/StudentWeis/ropy/pull/277)
- Address repository audit findings (#263) by @StudentWeis in [#263](https://github.com/StudentWeis/ropy/pull/263)
- Replace linux appindicator tray with ksni (#257) by @StudentWeis in [#257](https://github.com/StudentWeis/ropy/pull/257)
- Resolve repository audit findings (#255) by @StudentWeis in [#255](https://github.com/StudentWeis/ropy/pull/255)
- Resolve audit findings and retire legacy size collection (#253) by @StudentWeis in [#253](https://github.com/StudentWeis/ropy/pull/253)
- Apply consistent opacity and isolate promo presentation (#248) by @StudentWeis in [#248](https://github.com/StudentWeis/ropy/pull/248)
- Preserve clipboard confirmation lifecycle (#247) by @StudentWeis in [#247](https://github.com/StudentWeis/ropy/pull/247)
- Align checks and contributor contracts (#249) by @StudentWeis in [#249](https://github.com/StudentWeis/ropy/pull/249)
- Enable native window dragging on linux (#243) by @StudentWeis in [#243](https://github.com/StudentWeis/ropy/pull/243)
- Address audit findings and simplify settings state (#231) by @StudentWeis in [#231](https://github.com/StudentWeis/ropy/pull/231)
- Protect recovery history and report clipboard failures (#228) by @StudentWeis in [#228](https://github.com/StudentWeis/ropy/pull/228)
- Preserve audited failure and artifact boundaries (#216) by @StudentWeis in [#216](https://github.com/StudentWeis/ropy/pull/216)
- Clean failed captures and refresh history in background (#208) by @StudentWeis in [#208](https://github.com/StudentWeis/ropy/pull/208)

### 🚜 Refactor
- Unify board actions and shortcut bindings (#267) by @StudentWeis in [#267](https://github.com/StudentWeis/ropy/pull/267)
- Pin rust 1.99.1 and adopt recent std idioms (#265) by @StudentWeis in [#265](https://github.com/StudentWeis/ropy/pull/265)
- Remove cargo-machete (#251) by @StudentWeis in [#251](https://github.com/StudentWeis/ropy/pull/251)
- Replace custom localization with rust-i18n (#238) by @StudentWeis in [#238](https://github.com/StudentWeis/ropy/pull/238)
- Centralize native popup control (#232) by @StudentWeis in [#232](https://github.com/StudentWeis/ropy/pull/232)
- Borrow small images for thumbnails (#210) by @StudentWeis in [#210](https://github.com/StudentWeis/ropy/pull/210)
- Remove repository-local maintenance skills (#206) by @StudentWeis in [#206](https://github.com/StudentWeis/ropy/pull/206)

### 📚 Documentation
- Clarify native wayland support and validation (#235) by @StudentWeis in [#235](https://github.com/StudentWeis/ropy/pull/235)

### ⚙️ Miscellaneous Tasks
- Use stable rustfmt for all formatting checks (#261) by @StudentWeis in [#261](https://github.com/StudentWeis/ropy/pull/261)
- Enforce delivery gates and unify verification (#259) by @StudentWeis in [#259](https://github.com/StudentWeis/ropy/pull/259)
- Add manual desktop test artifacts (#242) by @StudentWeis in [#242](https://github.com/StudentWeis/ropy/pull/242)
- Sync wei-tools gitignore template (#240) by @StudentWeis in [#240](https://github.com/StudentWeis/ropy/pull/240)
- Upgrade gpui-kit to 0.7.3 (#226) by @StudentWeis in [#226](https://github.com/StudentWeis/ropy/pull/226)

## [0.5.7] - 2026-10-09

### 🚀 Features
- Decorate screenshots on a transparent canvas (#202) by @StudentWeis in [#202](https://github.com/StudentWeis/ropy/pull/202)
- Add coordination and health skills (#192) by @StudentWeis in [#192](https://github.com/StudentWeis/ropy/pull/192)
- Add staged updates and startup recovery (#190) by @StudentWeis in [#190](https://github.com/StudentWeis/ropy/pull/190)
- Add reproducible promotional screenshots (#188) by @StudentWeis in [#188](https://github.com/StudentWeis/ropy/pull/188)

### 🐛 Bug Fixes
- Preserve settings and expose startup failures (#200) by @StudentWeis in [#200](https://github.com/StudentWeis/ropy/pull/200)
- Position clipboard scrollbar in trailing gutter (#196) by @StudentWeis in [#196](https://github.com/StudentWeis/ropy/pull/196)
- Preserve clipboard data and enforce health checks (#194) by @StudentWeis in [#194](https://github.com/StudentWeis/ropy/pull/194)

### 🚜 Refactor
- Split desktop and core into a cargo workspace (#204) by @StudentWeis in [#204](https://github.com/StudentWeis/ropy/pull/204)
- Trim unused dependency features (#198) by @StudentWeis in [#198](https://github.com/StudentWeis/ropy/pull/198)

## [0.5.6] - 2026-10-08

### 🚀 Features
- Add code quality review skill (#156) by @StudentWeis in [#156](https://github.com/StudentWeis/ropy/pull/156)

### 🐛 Bug Fixes
- Recover history and hotkeys after failed operations (#168) by @StudentWeis in [#168](https://github.com/StudentWeis/ropy/pull/168)
- Resolve repository quality audit findings (#158) by @StudentWeis in [#158](https://github.com/StudentWeis/ropy/pull/158)
- Open history from tray left-click (#154) by @StudentWeis in [#154](https://github.com/StudentWeis/ropy/pull/154)

### 💼 Other
- Add development makefile (#176) by @StudentWeis in [#176](https://github.com/StudentWeis/ropy/pull/176)

### 🚜 Refactor
- Parallelize checks and restore dist release ownership (#182) by @StudentWeis in [#182](https://github.com/StudentWeis/ropy/pull/182)
- Adopt and apply official gpui kit guidance (#178) by @StudentWeis in [#178](https://github.com/StudentWeis/ropy/pull/178)
- Replace prek with hk (#180) by @StudentWeis in [#180](https://github.com/StudentWeis/ropy/pull/180)
- Migrate to gpui kit 0.7.1 (#174) by @StudentWeis in [#174](https://github.com/StudentWeis/ropy/pull/174)
- Upgrade to rust 1.99 and improve test diagnostics (#172) by @StudentWeis in [#172](https://github.com/StudentWeis/ropy/pull/172)

### 🧪 Testing
- Document cross-platform gui workflow (#160) by @StudentWeis in [#160](https://github.com/StudentWeis/ropy/pull/160)

### ⚙️ Miscellaneous Tasks
- Ignore local Codex MCP credentials (#166) by @StudentWeis in [#166](https://github.com/StudentWeis/ropy/pull/166)
- Remove obsolete CLAUDE files by @StudentWeis

## [0.5.5] - 2026-08-03

### 🐛 Bug Fixes
- Avoid anonymous API rate limits (#150) by @StudentWeis in [#150](https://github.com/StudentWeis/ropy/pull/150)

## [0.5.4] - 2026-08-03

### 🚀 Features
- Add category-switch keyboard shortcuts (#136) by @StudentWeis in [#136](https://github.com/StudentWeis/ropy/pull/136)

### 🐛 Bug Fixes
- Authenticate git-cliff with gh token (#146) by @StudentWeis in [#146](https://github.com/StudentWeis/ropy/pull/146)
- Use macOS login item autostart (#141) by @StudentWeis in [#141](https://github.com/StudentWeis/ropy/pull/141)

### 💼 Other
- Update Cargo.lock by @StudentWeis
- Upgrade cargo-dist to 0.32.0 (#148) by @StudentWeis in [#148](https://github.com/StudentWeis/ropy/pull/148)

### ⚙️ Miscellaneous Tasks
- Change init.sh permissions to executable by @StudentWeis
- Upgrade Rust to 1.97.1 (#144) by @StudentWeis in [#144](https://github.com/StudentWeis/ropy/pull/144)
- Bump rust toolchain to 1.96.0 and update dependencies (#137) by @StudentWeis in [#137](https://github.com/StudentWeis/ropy/pull/137)
- Update SKILL.md instructions and Cargo.toml dependency versions by @StudentWeis

## [0.5.3] - 2026-05-14

### 🚀 Features
- Add delete-confirm overlay rendering and i18n keys by @StudentWeis
- Replace tray Show button with Settings and About entries (#127) by @StudentWeis in [#127](https://github.com/StudentWeis/ropy/pull/127)
- Add tooltips to clear buttons and shorten Japanese labels (#125) by @StudentWeis in [#125](https://github.com/StudentWeis/ropy/pull/125)

### 🐛 Bug Fixes
- Use CurrentUser registry and normalise Scoop path on Windows (#133) by @StudentWeis in [#133](https://github.com/StudentWeis/ropy/pull/133)

### 🚜 Refactor
- Hoist background color onto shared base builder (#131) by @StudentWeis in [#131](https://github.com/StudentWeis/ropy/pull/131)
- Simplify delete-confirm overlay logic and deduplicate clamping (#129) by @StudentWeis in [#129](https://github.com/StudentWeis/ropy/pull/129)
- Inline validate.rs into settings.rs and remove settings/ folder (#123) by @StudentWeis in [#123](https://github.com/StudentWeis/ropy/pull/123)

### 📚 Documentation
- Update README with new preview functionality and clarify launch instructions by @StudentWeis

### ⚙️ Miscellaneous Tasks
- Update dependencies in Cargo.lock to latest versions by @StudentWeis
- Rename ropy-contribution-flow skill to contribution-flow (#121) by @StudentWeis in [#121](https://github.com/StudentWeis/ropy/pull/121)
- Remove redundant symlinks for claude skills and docs by @StudentWeis

## [0.5.2] - 2026-05-11

### 🚀 Features
- Hold preview while space is pressed (#112) by @StudentWeis in [#112](https://github.com/StudentWeis/ropy/pull/112)
- Always start hidden into tray (#100) by @StudentWeis in [#100](https://github.com/StudentWeis/ropy/pull/100)

### 🐛 Bug Fixes
- Preserve settings error details (#117) by @StudentWeis in [#117](https://github.com/StudentWeis/ropy/pull/117)
- Avoid blank reveal frame in grid mode (#115) by @StudentWeis in [#115](https://github.com/StudentWeis/ropy/pull/115)

### 💼 Other
- Remove unused profile settings in Cargo.toml by @StudentWeis
- Update dependencies to latest versions in Cargo.lock by @StudentWeis
- Update Cargo.toml with macOS bundle settings by @StudentWeis
- Upgrade tray-icon dependency to v0.24.0 by @StudentWeis

### 🚜 Refactor
- Add reveal selected record action in board actions by @StudentWeis
- Remove hex dependency (#119) by @StudentWeis in [#119](https://github.com/StudentWeis/ropy/pull/119)
- Replace GridRevealState with visibility-aware reveal (#110) by @StudentWeis in [#110](https://github.com/StudentWeis/ropy/pull/110)
- Group board state flags into typed state objects (#108) by @StudentWeis in [#108](https://github.com/StudentWeis/ropy/pull/108)
- Extract open_in_file_manager helper using cfg_select! (#106) by @StudentWeis in [#106](https://github.com/StudentWeis/ropy/pull/106)
- Unify per-platform dispatch in window helpers (#103) by @StudentWeis in [#103](https://github.com/StudentWeis/ropy/pull/103)

### 📚 Documentation
- Remove redundant theme content examples from contributing guides by @StudentWeis

## [0.5.1] - 2026-05-08

### 🐛 Bug Fixes
- Clamp scroll_top in grid masonry to prevent over-scroll hiding records (#93) by @StudentWeis in [#93](https://github.com/StudentWeis/ropy/pull/93)
- Improve about panel text contrast under transparent dark themes (#91) by @StudentWeis in [#91](https://github.com/StudentWeis/ropy/pull/91)
- Resolve precheck lint errors in x11 module (#83) by @StudentWeis in [#83](https://github.com/StudentWeis/ropy/pull/83)
- Bound channels and coalesce ui notifications (#73) by @StudentWeis in [#73](https://github.com/StudentWeis/ropy/pull/73)

### 💼 Other
- Tighten clippy lints and adjust cfg attributes for macOS compatibility by @StudentWeis

### 🚜 Refactor
- Move backend implementations into backend/ submodule (#95) by @StudentWeis in [#95](https://github.com/StudentWeis/ropy/pull/95)
- Embed section headings inside settings cards (#89) by @StudentWeis in [#89](https://github.com/StudentWeis/ropy/pull/89)
- Update visibility modifiers and function signatures across modules by @StudentWeis
- Migrate all mod.rs files to parent-named module files (#81) by @StudentWeis in [#81](https://github.com/StudentWeis/ropy/pull/81)
- Replace clippy::allow with clippy::expect annotations in tests by @StudentWeis
- Replace global clippy::pedantic allows with local annotations (#79) by @StudentWeis in [#79](https://github.com/StudentWeis/ropy/pull/79)
- Split repo.rs God file into sidecar + per-theme test modules (#71) by @StudentWeis in [#71](https://github.com/StudentWeis/ropy/pull/71)

### 📚 Documentation
- Update SKILL.md conventions section by @StudentWeis
- Update SKILL.md with improved git commands for PR merging process by @StudentWeis
- Simplify contribution flow skill and clean up issue template (#96) by @StudentWeis in [#96](https://github.com/StudentWeis/ropy/pull/96)
- Move markdown files to docs directory and update links accordingly. by @StudentWeis
- Audit and prune low-value comments across src/ (#77) by @StudentWeis in [#77](https://github.com/StudentWeis/ropy/pull/77)
- Remove outdated architecture review section from CODE_REVIEW.md by @StudentWeis
- Update acknowledgements section in README files by @StudentWeis

### 🎨 Styling
- Remove redundant comment in SKILL.md by @StudentWeis

## [0.5.0] - 2026-05-06

### 🎯 Key Updates Since 0.5.0-alpha

- **UI Layout Upgrade**: Added grid/list dual layout mode with Masonry waterfall layout and more compact cards
- **Storage Architecture Refactor**: Genericized Repository storage layer, switched default backend from sled to redb
- **Format Expansion**: Added RTF/HTML format support
- **Developer Experience**: Upgraded Rust toolchain to 1.95.0, optimized CI/CD workflows

## [0.5.0-rc.3] - 2026-04-29

### 🚀 Features
- Make grid layout more compact (#58) by @StudentWeis in [#58](https://github.com/StudentWeis/ropy/pull/58)

### 🚜 Refactor
- Split records list modules (#67) by @StudentWeis in [#67](https://github.com/StudentWeis/ropy/pull/67)
- Apply §5 high-ROI cleanups from CODE_REVIEW.md (#65) by @StudentWeis in [#65](https://github.com/StudentWeis/ropy/pull/65)
- Consolidate assets/icon into assets/icons (#63) by @StudentWeis in [#63](https://github.com/StudentWeis/ropy/pull/63)
- Parallelize test suite, serialize only stateful autostart tests (#61) by @StudentWeis in [#61](https://github.com/StudentWeis/ropy/pull/61)

### 📚 Documentation
- Remove outdated code review content by @StudentWeis
- Remove completed storage backend consolidation section from CODE_REVIEW.md by @StudentWeis

### ⚙️ Miscellaneous Tasks
- Update skill doc with git prune command by @StudentWeis

## [0.5.0-rc.2] - 2026-04-25

### 🐛 Bug Fixes
- Move record click handler to card level (#56) by @StudentWeis in [#56](https://github.com/StudentWeis/ropy/pull/56)

### 💼 Other
- Upgrade tray-icon dependency to v0.22.1 by @StudentWeis

### 🚜 Refactor
- Genericize repository storage (#54) by @StudentWeis in [#54](https://github.com/StudentWeis/ropy/pull/54)
- Replace per-function expect_used allow with module-level cfg_attr by @StudentWeis in [#51](https://github.com/StudentWeis/ropy/pull/51)
- Split start_tray_handler into focused helpers (#48) by @StudentWeis in [#48](https://github.com/StudentWeis/ropy/pull/48)

### 📚 Documentation
- Update README with new features and layout options by @StudentWeis

### ⚡ Performance
- Use opt-level 3 in release profile for better runtime performance (#52) by @StudentWeis in [#52](https://github.com/StudentWeis/ropy/pull/52)

### ⚙️ Miscellaneous Tasks
- Drop pr-title workflow, bump checkout to v6, slim contribution skill by @StudentWeis in [#49](https://github.com/StudentWeis/ropy/pull/49)
- Add contribution workflow and issue templates for Ropy by @StudentWeis
- Update dependencies for improved stability and performance by @StudentWeis

## [0.5.0-rc.1] - 2026-04-18

### 🚀 Features
- Implement grid layout for records with masonry placement and enhance search functionality by @StudentWeis
- Enhance Windows support with additional UI features and improve window geometry handling by @StudentWeis
- Add layout mode selection with list/grid options by @StudentWeis

### 🐛 Bug Fixes
- Add auto-hide behavior for secondary panels and corresponding tests by @StudentWeis

### 💼 Other
- Add release management script and config updates by @StudentWeis

### 🚜 Refactor
- Improve code structure and add tests for repository modules by @StudentWeis
- Remove unused panel auto-hide logic by @StudentWeis
- Update imports and method calls for consistency by @StudentWeis
- Update Rust toolchain to 1.95.0 and refactor hotkey handling with cfg_select by @StudentWeis

### 📚 Documentation
- Add SKILL.md files for gpui layout, style, performance, and styling skills by @StudentWeis

### ⚙️ Miscellaneous Tasks
- Add symbolic links for claude skills and docs by @StudentWeis
- Update dependencies and improve formatting in Cargo.toml and Cargo.lock by @StudentWeis

## [0.5.0-beta] - 2026-04-16

### 🚀 Features
- Add success notification for settings updates by @StudentWeis

### 🐛 Bug Fixes
- Add InteractiveElement import in common.rs by @ZhBF
- Add new SVG icons for circle check, circle x, and triangle alert by @StudentWeis

### 💼 Other
- Remove unused rtk related configurations and scripts by @StudentWeis

### 🚜 Refactor
- Simplify list item styling logic by @StudentWeis
- Simplify social link button rendering logic, remove border by @StudentWeis
- Add cfg target for InteractiveElement import by @StudentWeis
- Add icon allowlist and common panel components by @StudentWeis
- Enhance about panel layout with border styling by @StudentWeis

### 📚 Documentation
- Add scoop extra bucket instruction by @StudentWeis

### 🎨 Styling
- Remove spaces around redirection operators in shell scripts by @StudentWeis

## [0.5.0-alpha] - 2026-04-09

### 🚀 Features
- Add support for RTF/HTML by @StudentWeis

### 🚜 Refactor
- Update default clipboard backend from sled to redb by @StudentWeis

## [0.4.5] - 2026-04-08

### 🚀 Features
- Add prerelease update option and simplify architecture docs by @StudentWeis
- Add social media links in about panel by @StudentWeis

### 🚜 Refactor
- Split large modules into smaller components for better maintainability by @StudentWeis
- Replace booleans with ActivePanel enum for panel visibility management by @StudentWeis
- Simplify record filtering logic and improve sync handling by @StudentWeis
- Remove unused dhat heap profiling code by @StudentWeis
- Update clipboard event handling to use unit type and improve async task management by @StudentWeis
- Simplify click event handling in header and updater UI components by @StudentWeis
- Use weak references and improve async handling in GUI components by @StudentWeis
- Add storage validation and improve logging setup by @StudentWeis
- Adjust padding in settings header layout by @StudentWeis
- Update links in CONTRIBUTING files and adjust settings panel layout by @StudentWeis
- Update color values in nord-light theme configuration by @StudentWeis
- Split board module into smaller components by @StudentWeis

### 📚 Documentation
- Add gpui patterns and testing skills docs by @StudentWeis
- Add comprehensive GPUI element skill documentation by @StudentWeis
- Add SKILL.md files for gpui-action and gpui-event skills by @StudentWeis
- Add comprehensive entity management documentation and project review report by @StudentWeis
- Update image link for Ropy Dark in README by @StudentWeis

## [0.4.4] - 2026-04-08

### 🚀 Features
- Instantly save configuration by @StudentWeis

### 🐛 Bug Fixes
- Handle missing OUT_DIR and invalid icon path in Windows resource compilation by @StudentWeis
- Update search field background color by @StudentWeis

### 💼 Other
- Upgrade tray-icon, semver, zip versions in Cargo.toml by @StudentWeis

### 🚜 Refactor
- Add section labels for settings panel by @StudentWeis
- Move settings editor fields into dedicated struct by @StudentWeis

### 📚 Documentation
- Add windows installation instructions for ropy by @StudentWeis
- Add star history chart to READMEs by @StudentWeis

### ⚙️ Miscellaneous Tasks
- Add open directories setting option by @StudentWeis

## [0.4.3] - 2026-04-07

### 🚀 Features
- Add option to clear only ordinary clipboard records by @StudentWeis
- Add window opacity setting functionality by @StudentWeis

### 🚜 Refactor
- Adjust preview limits for records list display by @StudentWeis
- Remove unused clear button and add clear history setting functionality by @StudentWeis
- Change setting for immediate paste confirmation mode by @StudentWeis

### 📚 Documentation
- Add contributing guidelines in English and Chinese by @StudentWeis
- Move testing docs and update references by @StudentWeis
- Update README images and features description by @StudentWeis

### ⚙️ Miscellaneous Tasks
- Update locale keys for clear history setting across multiple languages by @StudentWeis
- Update dependencies and use static xz2 by @StudentWeis
- Reorder target platforms in dist configuration by @StudentWeis

## [0.4.2] - 2026-04-01

### 🚀 Features

- Add redb backend and improve abstraction layers by @StudentWeis
- Add file path support and related UI updates by @StudentWeis

### 🐛 Bug Fixes

- Improve error handling and logging across multiple modules by @StudentWeis

### 💼 Other

- Add dhat heap profiling support and related docs updates by @StudentWeis
- Update Cargo.toml dependencies and script paths by @StudentWeis

### 🚜 Refactor

- Improve image handling and thumbnail generation logic by @StudentWeis
- Extract hardcoded values into constants and improve code readability by @StudentWeis
- Cache display names for themes and languages by @StudentWeis

### 🧪 Testing

- Add unit tests for clipboard and updater modules by @StudentWeis

### ⚙️ Miscellaneous Tasks

- Add script for checking theme files consistency and validity of color values. by @StudentWeis

## [0.4.1] - 2026-04-01

### 🚀 Features

- Add search icon by @StudentWeis
- Enhance theme system and add more themes by @StudentWeis
- Exclude pinned and favorite records from history limits by @StudentWeis

### 🚜 Refactor

- Replace Mutex with RwLock for shared records and update synchronization utilities by @StudentWeis
- Add lock_or_recover function for safe mutex handling and replace duplicated lock handling with lock_or_recover in multiple modules by @StudentWeis
- Implement CurlCommandBuilder to streamline HTTP requests by @StudentWeis
- Remove dead code and unused error variants across multiple modules by @StudentWeis
- Optimize cleanup process in ClipboardRepository to reduce I/O frequency by @StudentWeis
- Enhance tray event handling with async channels and dedicated forwarders by @StudentWeis
- Replace hotkey polling with blocking channel bridges by @StudentWeis

## [0.4.0] - 2026-03-30

### 🚀 Features
- Add favorite functionality and improve UI elements by @StudentWeis

### 🐛 Bug Fixes
- Fix panic with message: "Failed to get reply" ... by @eatradish

### 🚜 Refactor
- Adjust list state measurement to improve scroll performance by @StudentWeis
- Add global tray state registration and adjust storage limit defaults by @StudentWeis
- Reduce the logo.png file size and enhance tray icon loading functionality by @StudentWeis
- Optimize record filtering and improve rendering logic by @StudentWeis
- Reduce size of image thumbnail by @StudentWeis
- Refuce sled memory cache and add memory profiling script by @StudentWeis
- Improve settings panel rendering logic by @StudentWeis

### 📚 Documentation
- Update README and Architecture docs by @StudentWeis
- Add doc of RTF support by @StudentWeis

## [0.3.6] - 2026-03-24

### 🚀 Features

- Enhance update process with progress reporting and add RTK documentation by @StudentWeis
- Implement GPUI global state for I18n and update translation access by @StudentWeis
- Use global instead of Arc<Rwlock<Setting>> by @StudentWeis

### 🚜 Refactor

- Streamline search button creation and improve button styling by @StudentWeis
- Simplify search functionality by removing match modes and implementing whole word search by @StudentWeis
- Implement GlobalRepository for shared clipboard access across components by @StudentWeis
- Streamline I18n loading and registration in application launch by @StudentWeis
- Replace AsyncApp with App context in clipboard and GUI modules by @StudentWeis
- Organized the components in the board module by @StudentWeis

### ⚙️ Miscellaneous Tasks

- Add more pre-commit checks and rename script dir by @StudentWeis
- Remove ai doc and clean the code by @StudentWeis

## [0.3.5] - 2026-03-20

### 🚀 Features

- Update tray icon handling and improve menu translation logic by @StudentWeis
- Add clear_search method to reset search input and blur focus when hiding the window by @StudentWeis
- Implement advanced search options with case sensitivity and match modes by @StudentWeis

### 🐛 Bug Fixes

- Ensure notify window when unpin by @StudentWeis
- Update search input placeholder to use internationalization by @StudentWeis

### ⚙️ Miscellaneous Tasks

- Simplify some titles in English, Japanese, and Chinese translations by @StudentWeis
- Add pre-commit hooks and scripts for code checks and version updates by @StudentWeis

## [0.3.4] - 2026-03-17

### 🚀 Features

- Add user-friendly network error message for update failures by @StudentWeis
- Enhance list item rendering with improved hover and selection styles by @StudentWeis

### 💼 Other

- Add script to record build sizes and append to CSV by @StudentWeis
- Remove issue templates from repository by @StudentWeis
- Update dependencies and CI configurations for improved stability by @StudentWeis
- Add icon file checker script by @StudentWeis

### 🚜 Refactor

- Add records list module and refactor clipboard rendering logic by @StudentWeis

### 🧪 Testing

- Add comprehensive tests for repository and time index functionality by @StudentWeis

## [0.3.3] - 2026-03-13

### 🚀 Features

- Add content type filter for clipboard history with toggle buttons by @StudentWeis
- Add confirmation dialog for clear all button by @StudentWeis
- Update settings to open log and config directories by @StudentWeis
- Separate max storage and display records settings by @StudentWeis

### 🚜 Refactor

- Simplify clipboard event handling and key binding logic by @StudentWeis
- Extract app orchestration from gui into top-level app module by @StudentWeis
- Move clipboard event handler from listener.rs to gui/app.rs by @StudentWeis
- Reorganize logging and content hash utilities by @StudentWeis
- Remove update section from settings panel to about panel by @StudentWeis

### ⚙️ Miscellaneous Tasks

- Update image links for Ropy Dark and Light in README by @StudentWeis
- Update dependencies for image, tempfile, and enigo packages by @StudentWeis

## [0.3.2] - 2026-03-12

### 🚀 Features

- Add hotkey recording functionality by @StudentWeis
- Add validation and warning for max history input in settings by @StudentWeis
- Enhance settings panel layout with improved scrolling and size handling by @StudentWeis
- Add notifications for settings save status by @StudentWeis
- Add configurable confirm action modes for clipboard interactions by @StudentWeis
- Enhance record filtering by search query in RopyBoard by @StudentWeis

### 🐛 Bug Fixes
- Remove vim key bindings in action to avoid serach error by @StudentWeis

## [0.3.1] - 2026-03-10

### Attention

This update includes a breaking change: the auto-deduplication feature will upgrade the database schema version, which will automatically clear all history records and recreate the database on startup. This change is irreversible, so please make sure to back up your data before upgrading!

破坏性更新提示：自动去重功能将升级数据库模式版本，这将自动清除所有历史记录并在启动时重新创建数据库。此更改不可逆，请确保在升级前备份您的重要数据！

### 🚀 Features

- Add prek configuration by @StudentWeis
- Add hover preview settings and UI toggle by @StudentWeis
- Enhance records list rendering with scrollbar by @StudentWeis
- Add help panel with keyboard shortcuts and corresponding translations by @StudentWeis
- Implement lightweight time index for efficient chronological queries by @StudentWeis
- Migrate serialization from serde_json to postcard for ClipboardRecord

### 🚜 Refactor

- Update async handling in RopyBoard for background tasks by @StudentWeis
- Remove sysinfo dependency by @StudentWeis
- Change filtered_records to use Arc by @StudentWeis

## [0.3.0] - 2026-03-09

### Attention

This update includes a breaking change: the auto-deduplication feature will upgrade the database schema version, which will automatically clear all history records and recreate the database on startup. This change is irreversible, so please make sure to back up your data before upgrading!

破坏性更新提示：自动去重功能将升级数据库模式版本，这将自动清除所有历史记录并在启动时重新创建数据库。此更改不可逆，请确保在升级前备份您的重要数据！

### 🚀 Features
- Implement record pinning functionality and update related UI components by @StudentWeis
- Implement clipboard record deduplication using content hash and update repository logic by @StudentWeis
- Add vim-like key-binding(j/k/d/q) by @StudentWeis
- Add "Open Log File" option in settings and implement log directory retrieval by @StudentWeis

### 🚜 Refactor
- Use a boolean pinned field instead of Category enum for pinning functionality by @StudentWeis
- Split i18n mod.rs into error, language, and translations submodules and re-export public types by @StudentWeis

### ⚙️ Miscellaneous Tasks
- Update image dependency version to 0.25.9 by @StudentWeis
- Update dependencies and toolchain version to 1.94 by @StudentWeis

## [0.2.4] - 2026-02-28

### 🐛 Bug Fixes

- Prevent event propagation on mouse down for settings header buttons in Windows OS by @StudentWeis

### 🚜 Refactor

- Add i18n checkt script and improve localization consistency by @StudentWeis
- Enhance multi-language support and improve language handling by @StudentWeis

### ⚙️ Miscellaneous Tasks

- Update dependencies and improve code organization by @StudentWeis

## [0.2.3] - 2026-02-27

### 🚜 Refactor

- Move about and setting panel to new mod by @StudentWeis
- Beautify the settings page by @StudentWeis

## [0.2.2] - 2026-02-27

### 🚀 Features

- Add auto-update functionality with version checking and installation by @StudentWeis

## [0.2.1] - 2026-02-10

### 🚀 Features

- Integrate tracing for improved logging and error handling by @StudentWeis

### 🐛 Bug Fixes

- Fix windows problem from clippy refactor by @StudentWeis

### 🚜 Refactor

- Clean up code and improve linting compliance across multiple files by @StudentWeis
- Use strict clippy lints to improve the quality of code by @StudentWeis
- Remove debug RSS monitor functionality and related code by @StudentWeis

## [0.2.0] - 2026-01-26

### 🚀 Features

- Add Japanese translations by @ZhBF
- Update cross-platform support CI workflow. by @StudentWeis

### 🐛 Bug Fixes

- Fix missing var name change on linux by @eatradish in [#39](https://github.com/StudentWeis/ropy/pull/39)
- (windows) pin to top functionality by @StudentWeis
- Ensure init gtk and build tray icon on same thread on linux... by @eatradish in [#34](https://github.com/StudentWeis/ropy/pull/34)

### 🚜 Refactor

- Improve the logic of the Settings page and clean the code by @StudentWeis
- Simplify the function start_window_drag import by @StudentWeis
- Improve import organization and simplify code structure across multiple files by @StudentWeis
- Simplify the logic of "pin to top" by @StudentWeis

### ⚙️ Miscellaneous Tasks

- Reorganize imports and update precheck script for nightly compatibility by @StudentWeis
- Update dependencies and improve import organization by @StudentWeis

## [0.2.0-beta] - 2026-01-12

### 🚀 Features

- Add support for preserving scroll position during record deletion by @StudentWeis
- Add linux platform support (#31) by @eatradish in [#31](https://github.com/StudentWeis/ropy/pull/31)

### 🐛 Bug Fixes

- Fix build on non linux platform by @eatradish in [#32](https://github.com/StudentWeis/ropy/pull/32)
- Handle settings exit in hide action by @StudentWeis in [#30](https://github.com/StudentWeis/ropy/pull/30)
- Clean up auto-start manager logic in windows by @StudentWeis

### 🚜 Refactor

- Reorganize tray and app module imports and functions by @StudentWeis

### 📚 Documentation

- Update README and TODO by @StudentWeis

### New Contributors

- @eatradish made his first contribution in [#32](https://github.com/StudentWeis/ropy/pull/32)

## [0.2.0-alpha] - 2026-01-04

### 🚀 Features

- Implement preview toggle for clipboard records with hotkey by @StudentWeis in [#27](https://github.com/StudentWeis/ropy/pull/27)
- Add preview functionality for clipboard records by @StudentWeis
- Add about panel with version info and GitHub link by @StudentWeis
- Add hotkey configuration and validation with user hints by @StudentWeis
- Support i18n by @Copilot
- Support auto startup in silent mode by @ZhBF
- Keep window open after copying when "Pin to Top" is enabled by @StudentWeis
- Add rust-embed for asset management and include clear-all and pin-to-top SVG icons by @StudentWeis
- Implement window pinning functionality and add gpui-component-assets by @StudentWeis
- Enhance tray icon functionality with left-click event handling by @StudentWeis

### 🐛 Bug Fixes

- Use current max history records from settings as fallback in RopyBoard by @StudentWeis
- Failed to initialize tray icon on auto startup by @ZhBF
- Clear all records will clear the last copy state by @StudentWeis
- Ensure proper use of image record click operations and refactor the clipboard mod by @StudentWeis
- Deduplicate clipboard images on Windows by @ZhBF

### 🚜 Refactor

- Improve image tooltip handling by @StudentWeis
- Refresh window after copy something by @StudentWeis
- Enhance load_initial_records to use configurable max history records and streamline tray handler action dispatching by @StudentWeis
- Remove gpui-component-assets to reduce the app size by @StudentWeis
- Update clipboard and tray handling to use async execution model by @StudentWeis

### 📚 Documentation

- Update doc of clipboard listener to notify UI for refresh after record update by @StudentWeis
- Add Chinese version of README by @Copilot
- Add issue templates for bug reports and feature requests by @StudentWeis

## [0.1.4] - 2025-12-22

### 🐛 Bug Fixes

- Figure the problem of test of clear in repository that deletes user data by @StudentWeis

### 🚜 Refactor

- Simplify error message formatting across multiple files by @StudentWeis
- Streamline hotkey listener setup and improve event handling by @StudentWeis
- Integrate async-channel for clipboard image handling and enhance clipboard listener by @StudentWeis
- Enhance clipboard image handling and simplify record delete by @StudentWeis
- Add script to build and package macOS DMG for Ropy by @StudentWeis

### 📚 Documentation

- Update concurrency documentation to clarify threading model and message passing flow by @StudentWeis

## [0.1.3] - 2025-12-20

### 🐛 Bug Fixes

- Fix window dragging on Windows by @ZhBF

### 🚜 Refactor

- Simplify the logic of render record list and clean the code by @StudentWeis

### 📚 Documentation

- Update README for clarity and remove outdated images by @StudentWeis

## [0.1.2] - 2025-12-19

### 🚀 Features

- Enhance clipboard copy with background processing and update TODO list by @StudentWeis
- Add build script for Windows icon by @ZhBF

### 🐛 Bug Fixes

- When hiding the window on Windows would leave a minimized artifact on the desktop by @ZhBF
- Use conditional compilation for Windows target in build script by @ZhBF

## [0.1.1] - 2025-12-18

### 🚀 Features

- Add support for hex color parsing in clipboard content display by @StudentWeis

### 🐛 Bug Fixes

- Correct usage of hide_window function in record click handler by @StudentWeis

### 📚 Documentation

- Add usage instructions to README for clipboard management features by @StudentWeis
- Update README with enhanced visuals and installation instructions; add new asset images by @StudentWeis

## [0.1.0] - 2025-12-18

### 🚀 Features

- Add custom GitHub runners for macOS builds in dist configuration by @StudentWeis
- Add initial configuration for CI/CD with GitHub Actions and dist by @StudentWeis
- Implement auto-start functionality with configuration options by @StudentWeis
- Add theme management with light, dark, and system options by @StudentWeis
- Refactor RopyBoard component and add settings management by @StudentWeis
- Implement system tray functionality and enhance README with new features by @StudentWeis
- Add support for saving and managing image clipboard records by @StudentWeis
- Add image handling to clipboard with saving and retrieval functionality by @StudentWeis
- Add keyboard navigation and confirmation for hiding records in RopyBoard by @StudentWeis
- Add keyboard navigation for selection in GUI by @StudentWeis
- Implement record deletion functionality in clipboard repository and update GUI rendering by @StudentWeis
- Update timestamp handling to use local time in clipboard models and repository by @StudentWeis
- (windows) simplify memory reporting in RSS monitor and improve single instance window activation by @StudentWeis
- Apply dark theme to window creation and remove text color from search input by @StudentWeis
- Enhance clipboard repository with search functionality by @StudentWeis
- Enhance windows single instance handling by activating existing window or showing message box by @StudentWeis
- Add repository handling to RopyBoard; implement clear history functionality by @StudentWeis
- Refactor RopyBoard to remove visibility handling; add active window action by @StudentWeis
- Add single instance handling for Windows; update README for cross-platform support by @StudentWeis
- Improve window management for RopyBoard with OS-specific handling; enhance hotkey registration logic by @StudentWeis
- Add Windows support with new dependencies and hotkey handling; improve window management by @StudentWeis
- Enhance RopyBoard with quit action and update visibility toggle method by @StudentWeis
- Add focus out handling to RopyBoard for automatic window hiding by @StudentWeis
- Enhance RopyBoard with focus handling and window integration; add key binding for visibility toggle by @StudentWeis
- Update .gitignore and enhance Cargo.toml with metadata; modify window creation to remove titlebar by @StudentWeis
- Add macOS support for accessory application mode by @StudentWeis
- Enhance RopyBoard with visibility toggle and update window creation by @StudentWeis
- Add clipboard writer module and list of clib records and refactor the code by @StudentWeis
- Implement clipboard history repository with persistence and deduplication by @StudentWeis
- Add global hotkey functionality and integrate with clipboard monitoring by @StudentWeis
- Implement clipboard listener and integrate with GUI by @StudentWeis
- Add sysinfo dependency and implement RSS monitoring in debug mode by @StudentWeis

### 🐛 Bug Fixes

- Enhance macOS bundle build process and output handling by @StudentWeis
- Resolve unused imports and variable warnings by @ZhBF
- Use dark-light crate for Windows theme detection by @StudentWeis in [#2](https://github.com/StudentWeis/ropy/pull/2)
- Use dark-light crate for Windows theme detection to resolve build errors by @ZhBF
- Improve focus handling in settings button by @StudentWeis
- Avoid the conflict between the search input number hotkey by @StudentWeis
- (macOS) add codesign identity for macOS application packaging by @StudentWeis

### 🚜 Refactor

- Update TODO list and improve active window handling in RopyBoard by @StudentWeis
- Update AppTheme::get_theme to simplify system theme detection logic by @StudentWeis
- Update clipboard listener documentation and improve hotkey monitor initialization by @StudentWeis
- Check duplicate content in clipboard mod instead of repository mod by @StudentWeis
- Improve code formatting and enhance focus handling in RopyBoard by @StudentWeis
- Improve code organization and enhance theme handling in GUI components by @StudentWeis
- Update README and code comments to improve clarity and consistency by @StudentWeis
- Change clipboard listener to use event-driven watching by @StudentWeis
- Divide repository mod by @StudentWeis
- Clean the code by @StudentWeis
- Clean the code by @StudentWeis

### ⚙️ Miscellaneous Tasks

- Bump version to 0.1.0 by @StudentWeis
- Update README and TODO files, enhance image display in GUI by @StudentWeis

### New Contributors

- @StudentWeis made their first contribution
- @ZhBF made their first contribution
