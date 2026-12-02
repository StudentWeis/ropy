<!--
PR title follows the commit rules in .agents/skills/contribution-flow/SKILL.md:
imperative observable outcome, no Conventional Commits type: prefix, ~70 chars max.
Example: Keep clipboard history when capture fails
-->

## Summary

<!-- One or two sentences explaining what this PR does and why. -->

## Linked Issue

Closes #

<!-- Follow the Issue policy in .agents/skills/contribution-flow/SKILL.md.
If the user explicitly requested skipping the Issue, record that request here. -->

## Changes

<!-- Bullet list of the concrete changes made. -->
-
-

## Testing

<!-- How did you verify the change? Commands, manual steps, screenshots, etc. -->
- [ ] The selected `scripts/precheck.sh` gate passes locally
- [ ] New / updated tests cover the change

## Self-Check

- [ ] PR title describes the observable outcome and follows repository commit rules
- [ ] The selected gate passes locally: `scripts/precheck.sh`, or `scripts/precheck.sh --check --light` for Markdown-only changes
- [ ] Branch is rebased onto latest `origin/main` and intermediate commits are squashed into clean, atomic commit(s) before merge
- [ ] No hardcoded user-facing strings — i18n keys added to all locale files
- [ ] Errors defined with `thiserror` (no manual `impl Display/Error`)
- [ ] `CHANGELOG.md` updated under `## Unreleased` for user-visible changes (or N/A)
- [ ] No unrelated changes mixed in
