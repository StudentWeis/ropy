---
name: contribution-flow
description: Repository contribution workflow for Ropy changes intended for commit. Covers Issue handling, branch setup, changelog updates, verification gates, commit and PR conventions, pre-merge squash-rebase, CI checks, rebase merge authorization, and local cleanup.
---

# Contribution flow

Run commands from the repository root. Follow `AGENTS.md` for coding and testing rules. Stop at the user's requested stage; implementing a change does not by itself authorize committing, pushing, or merging.

## Project settings

Maintain these repository-specific settings to match the project configuration; reference `.github/` templates instead of duplicating their checklists:

- **Default branch**: `main`
- **Language**: English (keep `CONTRIBUTING.md` and `CONTRIBUTING.zh-CN.md` aligned when contribution rules change)
- **Issue policy**: Open or reuse an Issue using the matching form in `.github/ISSUE_TEMPLATE/` (`feature_request.yml`, `bug_report.yml`, `refactor.yml`, `docs.yml`, or `maintenance.yml`); skip an Issue only at the user's explicit request and record the skip in the PR description.
- **PR template**: `.github/PULL_REQUEST_TEMPLATE.md` (mandatory)
- **Local gate**: `./scripts/precheck.sh` for code, checks, templates, configuration, or assets; `./scripts/precheck.sh --check --light` for Markdown and agent instructions only (see [Testing](../../../docs/testing.md))
- **Required CI checks**: `Precheck (fmt + clippy + test + i18n/icons/themes)`, `plan`, and any aggregate workflow checks on the latest PR head
- **Merge strategy**: Rebase merge after rebasing onto `origin/main` and squashing branch commits locally (`gh pr merge "<pr>" --rebase --match-head-commit "<head-sha>"`)
- **Commit convention**: Use the rules below; no Conventional Commits `type:` prefixes
- **Changelog**: `CHANGELOG.md` (user-facing surfaces: desktop UI, shortcuts, tray, preview window, bundled themes, translations, CLI flags, configuration/storage migrations, and auto-updater behavior)

## Commit and PR conventions

Apply these rules to final branch commits and PR titles (because merges use `--rebase`, the final commits on the branch land directly on `main`):

- **No `type:` prefix**: Do not use Conventional Commits prefixes (`feat:`, `fix:`, `chore:`, etc.). A single change often spans implementation, refactoring, tests, and docs, so one type distorts the summary.
- **Subject**: Write one imperative sentence describing the observable outcome, not the action, with no trailing period. Write `Keep clipboard history when capture fails`, not `fix clipboard`; never use vague titles such as `update`, `wip`, or `fix bug`. Use English.
- **Length and area**: Keep the subject within about 70 characters. Add an `area: ` prefix (such as `core: `, `gui: `, or `clipboard: `) only when the change is focused on one subsystem and needs disambiguation from other areas.
- **Body**: Explain why the change is needed and any constraints users or maintainers need to know. Include a body only when the subject cannot convey the motivation or the change is substantial; write 2 to 5 sentences or bullets without listing every file or restating the diff.
- **Audience**: Write for a reader who has not seen the conversation. Omit investigation history, discarded approaches, intermediate edits, tool usage, and local commands. State actual constraints directly instead of backward-looking phrases such as "preserve existing behavior".
- **Atomicity**: Keep one verifiable goal per final commit, with implementation, tests, and docs together. Separate unrelated changes—especially template syncs, dependency upgrades, and releases. Each final commit must pass repository checks and revert cleanly on its own.
- **Template syncs and releases**: Name the adopted capability for template syncs, such as `Adopt hk pre-commit checks`. Use `Release vX.Y.Z` for release commits.
- **Trailers**: Never add `Signed-off-by` or fabricate `Co-authored-by` emails. Only add `Assisted-by: <agent> <version> (<provider>/<model>)` when the repository explicitly requires AI attribution, using real runtime metadata rather than model-invented values; omit it by default.
- **Branch naming**: Use a short, descriptive lowercase `kebab-case` slug without a Conventional Commits prefix (prefix with `<issue>-` when linked to an Issue, such as `42-keep-history-on-capture-failure`).
- **Body files**: Allocate a separate `mktemp` file for each Issue or PR body, carry its absolute path across shells, delete only that file after successful creation, and retain it on failure for retry.

## Changelog

- **Same-PR update against latest tag**: Update `CHANGELOG.md` in the same pull request for significant user-visible changes by comparing the final behavior with the latest release tag rather than recording the sequence of commits that produced it.
- **Verify shipped behavior first**: Before adding a breaking-change or bug-fix entry, verify from the latest release tag that the previous or faulty behavior shipped. If the affected surface or behavior is itself unreleased, describe only its final contract in the relevant feature entry and omit the development-only correction.
- **Include and exclude**: Include upgrade and configuration or storage migrations, changes to Ropy's user-facing surfaces (desktop UI, shortcuts, tray, preview window, bundled themes, translations, CLI flags, and auto-updater behavior), new capabilities, correctness fixes, and meaningful performance improvements. Exclude tests, internal refactors, documentation, CI, tooling, and dependency maintenance unless they change user-observable behavior or resolve security advisories.
- **Structure and category order**: Keep the permanent `## Unreleased` section at the top. Group entries under `### Breaking changes`, `### Notable changes`, `### New features`, `### Improvements`, `### Performance improvements`, and `### Bug fixes` in that order, adding only categories that contain entries.
- **Phrasing and omissions**: Write one concise bullet per coherent user-observable outcome using consistent phrasing (`Remove ...`, `Disable ...`, or `<Surface> now ...` for breaking changes; `Add ...` for new features; imperative verbs for improvements; `Speed up ...` or `Reduce ...` for performance improvements; `<Surface> now ...` or `<Surface> no longer ...` for bug fixes). Give required migration steps for breaking changes, and omit pull request numbers, issue numbers, internal file paths or links, discarded intermediate contracts, and internal implementation mechanics.

## 1. Open or reuse the Issue

Reuse the task's existing Issue, including for delegated work. Otherwise pick the matching form in `.github/ISSUE_TEMPLATE/`:

| Change kind | Form | Label |
| --- | --- | --- |
| Feature or enhancement | `feature_request.yml` | `enhancement` |
| Bug fix | `bug_report.yml` | `bug` |
| Refactor or tech debt | `refactor.yml` | `refactor` |
| Documentation | `docs.yml` | `documentation` |
| Maintenance, CI, build, deps, tests | `maintenance.yml` | `maintenance` |

Issue forms are YAML for the GitHub web UI, so `gh` cannot paste one into an Issue body. Write a Markdown body that answers every required field of the chosen form and apply its label:

```sh
issue_body=$(mktemp "${TMPDIR:-/tmp}/ropy-issue.XXXXXX")
# Fill the body from the matching form's required fields before creating the Issue.
gh issue create --title "<subject>" --label "<form label>" --body-file "$issue_body"
```

Delete `$issue_body` after creation succeeds and record the Issue number as `<issue>`. Skip the Issue only at the user's explicit request, and record the skip in the PR description.

## 2. Workspace and branch

Inspect Git status before writing or switching branches.

When multi-agent workspace coordination (such as `coord` or `.agent-coordination/`) is active in this checkout, inspect active sessions and follow the coordinator's rules: register write scopes, verify `held_scopes`, and work in the returned worktree and branch. Do not switch an isolated coordination worktree to `main`.

In a shared worktree, designate one owner for staging, hooks, commits, pushes, and the PR, and record that owner and any Issue in handoffs; other workers edit only their held paths. Pause Git mutations if branch ownership or staged inputs are unclear. Never `stash`, `reset`, `clean`, or move someone else's changes to obtain a clean tree.

For an ordinary clean, unoccupied checkout, branch from fresh `main`:

```sh
git checkout main && git pull --ff-only &&
  git checkout -b "<issue>-<kebab-slug>"
```

## 3. Implement and run the gate

Follow `AGENTS.md` and [Testing](../../../docs/testing.md). Update `CHANGELOG.md` under `## Unreleased` per the Changelog rules for user-visible changes before running the gate. Choose the gate by what the commit contains:

- Code, checks, templates, configuration, or assets: `./scripts/precheck.sh`.
- Markdown and agent instructions only: `./scripts/precheck.sh --check --light`.

Nothing smaller replaces the selected gate; a single check script or targeted test run does not. Use `--check` when checks must not modify files. CI runs both phases for every PR, so a Markdown-only change still has to satisfy the full gate before merge. In shared worktrees, all included workers must finish their paths before combined verification and staging.

## 4. Commit

The Git owner stages only ready task files, including additions and deletions. Review the staged diff and status, and leave unrelated edits unstaged:

```sh
git add -- "<task-path>"
git diff --cached
git status --short
git commit -m "<subject>"
```

Add a commit body when needed, and include `Refs #<issue>` when linked to an Issue (omit `Refs` if the Issue was explicitly skipped). Never pass `--no-verify` to bypass failing hooks. Multiple intermediate commits are allowed while iterating on the PR branch, as long as they are rebased and squashed into clean, atomic commits before merge.

## 5. Push and open the PR

Fill `.github/PULL_REQUEST_TEMPLATE.md` into a new `mktemp` file. The template is mandatory.

```sh
pr_body=$(mktemp "${TMPDIR:-/tmp}/ropy-pr.XXXXXX")
# Fill the PR body before creating the PR.
git push -u origin HEAD &&
  gh pr create --base main --title "<subject>" --body-file "$pr_body"
```

Delete `$pr_body` after creation succeeds. Report the PR URL and record its number as `<pr>`.

## 6. Review, pre-merge squash-rebase, and CI

During active review, push fix commits to the same branch without force-pushing mid-review unless explicitly authorized.

Once review feedback is resolved and before merging, rebase the branch onto the latest upstream `main` and squash intermediate or review-iteration commits locally into clean, atomic commit(s) (one commit for a single-goal PR, with a final message that follows Commit and PR conventions):

```sh
git fetch origin main &&
  git rebase origin/main
```

If the branch has multiple intermediate commits for one goal, collapse them locally onto `origin/main` (for example with `git reset --soft origin/main` followed by a clean `git commit`, or an interactive rebase), re-run the selected precheck gate on the rewritten tip, and push safely with `--force-with-lease`:

```sh
git push --force-with-lease origin HEAD
```

Never use bare `--force`. Wait for all required CI checks on the latest rebased PR head `<head-sha>`, including the aggregate gate and required checks. A partial list of passing jobs is not a pass. Inspect failures with `gh run view "<run-id>" --log-failed`; never bypass failed, pending, or skipped required checks.

## 7. Merge when authorized

Merge only on explicit user instruction; "merge when CI passes" authorizes waiting and then merging. Recheck Git status, active coordination sessions, that the branch is rebased onto latest `origin/main` with clean squashed commit(s), the PR head SHA, and CI before merging. If another worker still depends on the branch or has unfinished PR changes, defer merge and cleanup without abandoning their work.

Merge using rebase merge (not GitHub `--squash` or `--merge`):

```sh
gh pr merge "<pr>" --rebase --match-head-commit "<head-sha>"
```

Record the contribution branch as `<branch>` and the checked head as `<head-sha>`. Confirm the PR is merged without relying on a local checkout or branch deletion, then continue to cleanup.

## 8. Clean up and report

After an authorized merge, finish local cleanup by default without a second confirmation unless asked to retain the branch.

Recheck Git status and active coordination sessions before cleanup. Require a clean worktree, no unfinished Git operation, no session or linked worktree depending on `<branch>` or this worktree's current `HEAD`, and verified preservation of all commits in the merged PR (`gh pr view "<pr>" --json state,headRefOid` shows `MERGED` at the local `<branch>` tip SHA, and `git cherry origin/main "<branch>"` shows every commit prefixed with `-`). For managed coordination worktrees, use the coordinator's cleanup procedure instead of manually deleting the branch or directory.

For an ordinary worktree that meets these conditions:

```sh
git checkout main &&
  git pull --ff-only &&
  git branch -d "<branch>" &&
  git fetch --prune
```

Because GitHub rebase merges rewrite committer timestamps and commit SHAs on `main`, `git branch -d` may decline even when all commits are preserved. Only after confirming `MERGED` at the exact local tip SHA and `git cherry` parity above, remove the verified local branch with `git branch -D "<branch>"`. If any other prerequisite is unmet or a command fails, stop cleanup, retain the remaining branch or worktree, and report the exact blocker without force-deleting or resetting. Apply the same preservation and usage checks before deleting a remote branch.

Report the PR URL, verification and CI status, merged head/commit, current local branch, and cleanup outcome. Distinguish "merged" from "cleanup complete", naming any retained branch or worktree and why it remains.
