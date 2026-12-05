# GitHub rules

How this repository is set up on GitHub, and the rules for working in it. They
apply to people and to AI coding agents alike. The settings below are applied
on GitHub; this page records them so they can be checked and restored.

## Branches

- `main` is the only long-lived branch. Every change reaches it through a pull
  request.
- One branch per change, named `type/short-name`: `feat/`, `fix/`, `docs/`,
  `ci/`, `refactor/`, `test/` or `chore/`. A module built in several PRs adds a
  number: `feat/region-formats-1`.
- **Never rename a branch that has an open PR.** GitHub closes the PR instead of
  following the rename. Choose the name before opening the PR; if it must
  change, open a new PR.
- A branch is deleted when its PR is merged (GitHub does it automatically). A
  branch whose PR was closed without merging is deleted once its work is
  merged elsewhere or abandoned. Local branches follow: `git fetch --prune`,
  then delete the local ones whose remote is gone.

## Pull requests

- One coherent change per PR. The description says what changes for the user,
  why, what was checked, and what the owner must check on a real PC before
  merging (the template asks for each).
- Run the four checks locally before pushing (CONTRIBUTING.md, "Build and
  check"). CI runs the same steps; it is not the place to find problems.
- The owner merges, after CI is green and after the real-PC checklist when the
  PR has one. Agents never merge without the owner's go-ahead.
- Merges are **squash merges** only. The commit title is the PR title (with
  its number); the body is left empty, since the PR keeps the description.
- No attribution lines (`Co-authored-by` and similar) in commits or PR
  descriptions.

## Protection of `main` (ruleset "Protect main")

Settings > Rules > Rulesets. Active, with no bypass:

| Rule | Why |
|---|---|
| Restrict deletions | `main` cannot be deleted. |
| Block force pushes | History on `main` is never rewritten. |
| Require linear history | No merge commits; matches squash-only. |
| Require a pull request, 0 approvals, squash only | No direct pushes. Approvals stay at 0: GitHub does not let a PR's author approve it, so one required approval would block a solo owner. |
| Require status check `Format, lint, test, build` (GitHub Actions) | The CI job must pass. "Up to date with `main`" is not required: it would mean a rebase and a new CI run for every PR merged after another. |

The check name is the CI job's `name:`. If the job is renamed, update the
ruleset in the same PR, or no PR can be merged.

If CI itself is broken and blocks every PR, set the ruleset to **Disabled**,
merge the fix, and set it back to **Active**. Do not add a permanent bypass:
anything using the owner's token (an agent included) could then push to
`main` directly.

## Protection of release tags (ruleset "Protect release tags")

Tags `v*`: restrict deletions, block force pushes, restrict updates. A
released version cannot be moved or deleted. Creating a tag stays allowed
(that is how a release starts, see the README, "Releasing").

## Repository settings

- Pull requests: squash merging only; "Automatically delete head branches" on;
  "Always suggest updating pull request branches" on; auto-merge off (the owner
  merges by hand).
- Features: Issues on; Wiki, Projects and Discussions off.
- Actions: default `GITHUB_TOKEN` permission is read-only; artifact and log
  retention 7 days.

## Security

- Secret scanning and push protection: on. A push that contains a recognised
  secret (an API key, a token) is refused. Never commit `.env` files,
  credentials or `CLAUDE.local.md`.
- Dependabot alerts and Dependabot security updates: on. A security update for
  a crate arrives as a PR; it goes through CI and the owner merges it like any
  other.
- Private vulnerability reporting: on. See [SECURITY.md](../SECURITY.md).

## GitHub Actions

The account is on the free plan. Storage for artifacts is small (it ran out in
November 2026, because of installers uploaded on every run), so:

- Every job has `timeout-minutes`; every workflow has `concurrency` (CI cancels
  older runs of the same branch; a release run is never cancelled).
- `permissions:` is set in every workflow, at the least it needs (`contents:
  read` for CI; `contents: write` only for the release workflow, which creates
  the draft release).
- Artifacts only on pull requests, with `retention-days: 1` and
  `continue-on-error: true`. Never on every push. Release binaries go to
  GitHub Releases, not artifacts.
- Push triggers only on `main` (plus `pull_request`), so a commit is not built
  twice.
- `windows-latest` is needed (the tests use the Windows registry); do not add
  other operating systems.
- Third-party actions are pinned to a full commit SHA with the version in a
  comment (`@<sha> # v4`). Dependabot proposes updates once a month, grouped in
  one PR (`.github/dependabot.yml`).
- Before adding a workflow or a step that uploads anything, estimate its cost:
  size x runs x retention.

## Not set up, on purpose

- **CODEOWNERS:** there is one maintainer, so it would add nothing.
- **Required approvals:** see above.
- **Dependabot version updates for Cargo:** egui and windows-sys updates change
  APIs; they are done by hand, one PR each. Security updates still come.
- **Issue templates:** not needed yet.
