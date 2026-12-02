## General Principles

- Reason from first principles — question assumptions before adopting patterns.
- Follow Clean Code, DRY, and KISS — favor clarity over cleverness.
- Don't over-abstract and keep it simple.

## Development

- Follow all the best practices outlined in the clippy lint.
- Define all error types with `thiserror` — avoid manual `impl Display/Error`.
- Build new UI components with the `component` module from `gpui-kit` (`gpui_kit::component`). Do not add a direct `gpui-component` dependency; follow the `ropy-gpui` adapter for API differences.
- Localize all user-facing strings — no hardcoded display text in source files.
- Follow the guidelines in [Testing](./docs/testing.md) for test design, naming and precheck usage.
- Log files can be viewed when troubleshooting problems.

## AI Collaboration Workflow

Any code change in this repository — by a human or an AI agent — MUST follow the contribution SOP defined in the [`contribution-flow`](./.agents/skills/contribution-flow/SKILL.md) skill.

That skill owns the process: when to open an Issue, branch naming, changelog updates, gate selection, commit and PR conventions, `scripts/precheck.sh` usage, pre-merge squash-rebase and rebase merge authorization. It does not own the checklists: `.github/ISSUE_TEMPLATE/` holds the Issue forms and `.github/PULL_REQUEST_TEMPLATE.md` holds the PR self-check, so change both together with the skill.

## Project Documentation

For writing, reviewing or migrating Ropy documentation, read the project [project-doc](./.agents/skills/project-doc/SKILL.md) skill. It owns documentation structure, fact sources, translation scope and verification expectations. Use the [documentation index](./docs/README.md) to find the page responsible for a task; do not duplicate contribution or GPUI rules here.

## GPUI Skills

For Ropy UI development, review, testing and GPUI upgrades, use the official [`gpui-kit`](./.agents/skills/gpui-kit/SKILL.md) skill together with the project [`ropy-gpui`](./.agents/skills/ropy-gpui/SKILL.md) adapter. For visible UI work, also use the official [`gpui-kit-design-guides`](./.agents/skills/gpui-kit-design-guides/SKILL.md) skill.

Keep both official skill directories identical to the upstream revision recorded in `ropy-gpui`. Put every Ropy-specific addition, correction, version constraint and verification instruction in `ropy-gpui`; do not modify the official copies. Resolve API differences against the installed source and Cargo.lock, and apply repository conventions through the adapter.
