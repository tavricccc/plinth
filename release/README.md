# Releasing dayleaf

Dispatch **Release** on `main` after merging the release PR. Give the workflow the approved
version and the merge commit SHA. CI and the package build run in parallel. Once CI passes
for that exact commit and the packages are built, the workflow creates the annotated version
tag and publishes the GitHub Release.

For maintenance or `release/*` branches, run **Release Tag** (or dispatch **Release** directly with `expected_version` and `expected_sha`) on that branch. It behaves like `main`: CI and the Windows build must succeed before `Publish release` creates the annotated `v*` tag and publishes the release.

## Normal release runbook

### Prepare the release pull request

1. Land feature and fix pull requests in `dev` after their Windows checks.
   Prepare the release against the current `main` and review its full diff. If the branches have
   diverged, reconcile their changes before choosing the release source. Preserve both histories
   until the candidate contains every change intended for this release.
2. Set `VERSION` to an unused version and add matching categorized entries at the top of `CHANGELOG.md` and
   `CHANGELOG.zh-CN.md`. Group changes under `### ✨ Feature` / `### ⚡ Optimization` / `### 🐛 Fixed`
   (`### ✨ 新功能` / `### ⚡ 优化与性能` / `### 🐛 问题修复` in Chinese, omitting empty sections), with one concise
   user-facing item per bullet ending in the resolved Issue link `([#N](https://github.com/tavricccc/dayleaf/issues/N))`
   (or PR link `([#N](https://github.com/tavricccc/dayleaf/pull/N))` when no separate Issue exists).
   `release/common/publish.mjs` extracts the `CHANGELOG.md` section automatically when publishing the GitHub Release.
3. Run the fast checks on the candidate before pushing it. Use the actual PR title and run the
   subject check against the branch that the PR targets.

   ```bash
   git fetch origin main dev
   GITHUB_BASE_REF=main bash scripts/check-commits.sh origin/main HEAD 'chore: prepare vX.Y.Z'
   git diff --check origin/main...HEAD
   cargo fmt --all --check
   cargo metadata --locked --no-deps --format-version 1 >/dev/null
   node release/common/check-release.mjs
   git ls-remote --tags origin "refs/tags/v$(node release/common/version.mjs)"
   ```

   The tag lookup must succeed and return no matches before preparing a new release.

4. Wait for both `CI` and `Commit messages` on the reviewed PR head, then promote it to `main`
   with a merge commit. If the branch also triggered CI on push, select the PR run with
   `gh run list --workflow ci.yml --event pull_request --commit <candidate-sha>`.

### Start and watch the release

Use the merged PR number and approved version. Start the workflow as soon as the PR merges.
The workflow validates the commit and version before building and checks CI before creating a tag.

```bash
release_pr='<merged PR number>'
release_version='<approved X.Y.Z>'
release_sha=$(gh pr view "$release_pr" --json state,mergeCommit \
  --jq 'select(.state == "MERGED") | .mergeCommit.oid')
test -n "$release_sha" &&
  gh workflow run release.yml --ref main \
    -f "expected_version=$release_version" -f "expected_sha=$release_sha"
```

Use the run ID in the dispatch response. The `Publish release` job verifies CI for that source
SHA and waits if CI is still running.

```bash
release_run='<Release run ID>'
gh run watch "$release_run" --exit-status
tag="v$release_version"
gh release view "$tag" --json tagName,isDraft,isPrerelease,publishedAt,assets,url
```

### Verify the published release

Check the release URL, `publishedAt`, channel, and asset list after the workflow succeeds. A
normal stable release has three packages, one appcast, and `SHA256SUMS`. Confirm that
`gh api 'repos/{owner}/{repo}/releases/latest' --jq .tag_name` returns the new tag if it is the
highest stable version. Record the signing status on the release page from the packaging
logs.

### Recover a failed release

| Failure | Recovery |
| --- | --- |
| Candidate CI fails on source or test behavior | Fix the candidate and verify the new head.  |
| `main` CI fails after dispatch | Resolve the CI failure on the approved SHA and rerun the failed release jobs. A source change requires a new merge commit and a new dispatch. |
| A runner, download, or upload fails transiently | Run `gh run rerun <run-id> --failed`, then `gh run watch <run-id> --exit-status`. This reuses successful jobs and reruns dependent jobs. |
| The tag exists but no packaging run started | Verify that `gh api "repos/{owner}/{repo}/commits/refs%2Ftags%2F$tag" --jq .sha` returns the approved merge commit. Run `gh workflow run release.yml --ref main -f "release_tag=$tag"`. |
| Packaging reveals a source fix after a tag was created | Review a new candidate with a fresh version and tag. Keep the original tag attached to its original source. |
| The release is already public but a follow-on step failed | Check the published assets and the channel result before retrying. The publisher refuses to replace an already published release. |

[GitHub Actions job retry behavior](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs)

## Versioning and channels

Dayleaf follows [Semantic Versioning 2.0.0](https://semver.org/) with a single `VERSION` file at the
repository root:

- **Core versions**:
  - `0.0.x` during early incubation, advancing to `0.1.0` at the first public milestone.
  - `0.x.y` before `1.0.0`: bump `MINOR` for new features or significant changes, `PATCH` for fixes.
  - `1.x.y` and above: bump `MAJOR` for breaking changes, `MINOR` for backwards-compatible features,
    and `PATCH` for backwards-compatible fixes.
- **Prereleases**: use `X.Y.Z-alpha.N`, `X.Y.Z-beta.N`, or `X.Y.Z-rc.N` with a positive integer
  suffix (`N >= 1`), always targeting the next stable version (`0.1.0-beta.1` -> `0.1.0-beta.2` ->
  `0.1.0`). The trailing integer is required because Windows MSI maps it to the 4th numeric field
  (`major.minor.patch.N`).
- **Branching & hotfixes**:
  - Prepare normal releases on `dev`. Review a pull request from `dev` to `main` and use a merge
    commit to bring the release into `main`. Dispatch **Release** with that exact merge commit
    and the approved version.
  - For an urgent patch to an older stable line, branch `release/vX.Y.x` from the target stable
    tag. Apply the fix, update `VERSION` and the changelogs, then run **Release Tag** on that
    branch. Bring the fix back to `main` and `dev` as needed.
- **Update channels**:
  - **Stable builds** (`X.Y.Z`) read a signed appcast from
    `https://github.com/tavricccc/dayleaf/releases/latest/download/appcast-windows.xml`. Publishing a newer
    stable release marks it as GitHub `latest` (older hotfixes do not steal `latest` from a newer
    minor/major release).
  - **Beta builds** (`X.Y.Z-beta.N`, `alpha`, `rc`) read a signed appcast from
    `https://raw.githubusercontent.com/tavricccc/dayleaf/update-channels/beta/appcast-windows.xml`. When a
    beta release publishes, `publish.mjs` syncs its signed appcasts onto the orphan
    `update-channels` branch (`beta/`), keeping GitHub Releases clean of metadata-only placeholder
    releases (if a legacy `beta` GitHub Release still exists for older `v0.0.8` clients, `publish.mjs`
    also refreshes its assets without ever creating a new one). When a stable release succeeds and is
    the newest published version overall, `publish.mjs` also syncs the stable appcasts to
    `update-channels` (`beta/`) so beta users graduate smoothly onto the stable release.

## Layout

| Path | Contents |
| --- | --- |
| `.github/workflows/release-tag.yml` | Validates release metadata on `main` or `release/*` and dispatches the Release build before tagging |
| `.github/workflows/release.yml` | Entry point: prepare, the Windows build, and the draft |
| `.github/workflows/release-{prepare,windows}.yml` | Reusable jobs called by `release.yml` |
| `.github/actions/build-setup/` | Shared source check and toolchain setup; pins the release Rust version |
| `release/windows/` | `package.ps1` (NSIS, MSI, portable zip), `sign.ps1`, `verify.ps1`, installer templates |
| `release/common/` | Version, build config, update signing, asset staging, publication |

## Version and source

The release version is the single line of the `VERSION` file at the repository root. Update it
on `dev` when preparing a version, then promote that change to `main` with the release PR.
The program reads the same file at compile time through the `dayleaf-version` crate.

The crates themselves carry no version: Cargo hashes a package's version into its build
artifacts, so a version in `Cargo.toml` would rebuild every crate from scratch on each release and
leave the old artifacts in `target`. `Cargo.lock` therefore does not change with the release
version. The Release workflow rejects a `Cargo.lock` that does not match `Cargo.toml`, a tag that
does not equal `v<version>`, a checkout that differs from the workflow's immutable commit, or a
tag that moved after the build began.

With `release_tag` set, a branch-context dispatch starts a new run on that existing tag. An
artifact-only run leaves all inputs empty and builds downloadable Actions artifacts for its ref.
For a retry of a parallel `main` release, rerun the failed jobs of the existing run. The
publication job accepts an existing tag during retry if it resolves to the approved commit.

## Signing configuration

Store signing credentials as repository or organization **Actions secrets**.

| Secrets | Purpose |
| --- | --- |
| `DAYLEAF_UPDATE_PRIVATE_KEY` | Required: contents of a current Sparkle exported key file, base64 encoding a 32-byte Ed25519 seed |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Optional Windows Authenticode provider; certificate is a base64-encoded PFX |

Without a Windows certificate, installers are unsigned. Updater signatures remain mandatory.

`DAYLEAF_UPDATE_PRIVATE_KEY` is a **Sparkle seed** that signs every update package and appcast. Store
it in this repository's Secrets; it is never shared with other projects. With the pinned Sparkle
tools, generate a dedicated Dayleaf key and export it using
`generate_keys --account io.github.tavricccc.dayleaf`, followed by
`generate_keys --account io.github.tavricccc.dayleaf -x <private-key-file>`. Use the exported file's contents as
the Secret; do not commit it. Older 96-byte Sparkle exports are rejected.
Keep this key across releases: an installed application trusts the public key embedded in its build.

The build derives `DAYLEAF_UPDATE_PUBLIC_KEY` from that seed and `DAYLEAF_UPDATE_CHANNELS` from the
version (see below). Neither needs a repository Variable.

## Artifacts and updates

| Platform | Release filenames, prefixed with `Dayleaf-<version>-` |
| --- | --- |
| Windows x86_64 | `windows-x64-setup.exe`, `windows-x64.msi`, `windows-x64-portable.zip` |

Each release also has a signed appcast for the in-app updater, `appcast-windows.xml`. It lists the
NSIS and MSI installers, each with its EdDSA signature; the portable zip is a download only. The
portable zip still reads the appcast and only notifies: the update button opens the downloads page,
or suggests `scoop update dayleaf` for Scoop. `SHA256SUMS` covers the assets assembled before
publication.

### Windows package managers

- **Scoop** (`dayleaf`): the bucket manifest lives at `bucket/dayleaf.json` so users can install via `scoop bucket add dayleaf https://github.com/tavricccc/dayleaf` and `scoop install dayleaf/dayleaf` (and the same manifest format is ready for `ScoopInstaller/Extras` once eligible). It depends on these release names staying unchanged: the tag `v<version>`, `Dayleaf-<version>-windows-x64-portable.zip`, `SHA256SUMS`, and `dayleaf.exe`, `bin\dayleaf.cmd`, and the `data` folder inside the zip. Scoop persists `data` across versions. After publishing a stable release, update `bucket/dayleaf.json` with `node release/windows/scoop.mjs --version <version> --checksums <path/to/SHA256SUMS>`. A Scoop install detects Scoop's install record (`scoop-install.json`, or legacy `install.json` + `manifest.json`) beside `dayleaf.exe` via `Delivery::Scoop` and tells the user to run `scoop update dayleaf` instead of self-updating.

### Stable & Beta update channels

Release builds embed both the stable (`https://github.com/tavricccc/dayleaf/releases/latest/download`)
and rolling beta (`https://raw.githubusercontent.com/tavricccc/dayleaf/update-channels/beta`) feed bases in
`DAYLEAF_UPDATE_CHANNELS`. Users can switch
between **Stable** and **Beta** inside **Settings › General › Updates** (`update.channel`).
When publishing a stable release, set it as the latest release to make its appcasts available to
installed clients, and `release/common/publish.mjs` also syncs newer stable feeds to the orphan
`update-channels` branch (`beta/`) so beta users graduate smoothly. Each appcast points to the installer under
`https://github.com/tavricccc/dayleaf/releases/download/v<version>/<file name>`.

The app bundles [English](../CHANGELOG.md) and [Simplified Chinese](../CHANGELOG.zh-CN.md)
release notes. Add a `## <version> · <date>` heading and categorized entries (`### ✨ Feature` /
`### ⚡ Optimization` / `### 🐛 Fixed` and Chinese equivalents) in each language before tagging.
`release/common/check-release.mjs` validates those sections, and `release/common/publish.mjs` builds
each GitHub Release body by combining the `CHANGELOG.md` section with `### ⏬ Download` and a link to
`CHANGELOG.zh-CN.md`. The in-app browser link points to the full GitHub release history.

Windows NSIS installations are per-user; MSI installations are per-machine and use the fixed
UpgradeCode `00FDC6A5-D527-59AE-B4A5-E051B25222F3`. Do not change it between releases. Each installer
writes `dayleaf-installation` beside the executable. The updater selects the matching NSIS/MSI
enclosure, verifies its signature, waits for the app to exit, installs silently, and restarts only
when requested. MSI updates request elevation when required. Portable installations
continue to use manual or Scoop updates.

## Verification and publication

Before uploading, the build checks signatures and exercises NSIS/MSI installation and the update
launcher using paths containing spaces.

The single publication job requires the verified Windows artifact. It refuses missing,
duplicate or unexpected assets, multiple drafts for the tag, and replacing an already published
Release. Retrying a draft replaces the same expected asset names. Once it passes
verification, `publish.mjs` publishes the release (unless `--draft` is passed), marks `latest` only
for the highest published stable version, and updates the rolling `beta` appcast channel when
applicable. Include the signing status and known platform limitations in the public release notes.

Before promoting a release, install the public Windows installer on a clean system. Exercise each advertised channel from download
through first launch, opening and saving a Markdown file, and updating from the last public version.
Confirm external-edit conflicts and unsaved-file recovery with a disposable example folder.
