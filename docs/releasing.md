# Releasing

## How a release happens

1. Changes land on `master` with changie entries in `.changes/unreleased/`.
2. `prepare-release.yml` batches them into `.changes/vX.Y.Z.md` and `CHANGELOG.md`, sets the version in `Cargo.toml` and `Cargo.lock`, and keeps the `release/next` PR up to date. Changed or Removed entries bump the minor version and Fixed bumps the patch, while the version is below 1.0.
3. Merging the PR puts a version on `master` that has notes in `.changes/` but no tag, so `release.yml` tags `vX.Y.Z` and builds:
   - macOS: a universal `.dmg`, and the `.zip` the updater installs
   - Windows: per-user Inno Setup installers for x64 and ARM64
   - Linux: an AppImage, a `.deb` and a `.tar.gz` for x86_64 and aarch64
4. The publish job writes `latest.json` (the update manifest, with release notes for the last 50 versions) and `SHA256SUMS`, signs both with minisign, attests every file, then publishes the release.

Run `release.yml` by hand to build every package without publishing. Pushing a `v*` tag that matches `Cargo.toml` releases without the PR.

A GitHub App opens the release PR, so CI runs on it, when the repository has the variable `UPDATER_CLIENT_ID` and the secret `UPDATER_PRIVATE_KEY` from an app installed on it with Contents and Pull requests write access. Without them the workflow's own token opens it, which needs Settings, Actions, General, Allow GitHub Actions to create pull requests, and CI only runs after closing and reopening the PR.

## One-time setup

Turn on immutable releases (Settings, General, Releases) and private vulnerability reporting (Settings, Advanced Security).

### Update signing key (required)

```sh
minisign -G -E -p crates/fullpedal-update/keys/release.pub -s ~/.minisign/fullpedal.key
```

`-E` makes an Ed25519 key, which every minisign version can verify; minisign 2's default post-quantum keys need minisign 2 and a `.minisig2` file name.

Commit `release.pub`. In a `release` environment (Settings, Environments) limited to the `master` branch and `v*` tags, add the secrets:

- `MINISIGN_SECRET_KEY`: the whole contents of `fullpedal.key`
- `MINISIGN_PASSWORD`: its password, if it has one

Keep a backup of the secret key offline. An app only installs updates signed by a key it was built with.

To rotate: add the new public key as another line in `release.pub` and release. Once most people have that version, switch the secrets to the new key and remove the old line.

### macOS signing and notarization

Without these, the app is signed ad hoc and only updates by hand. macOS also forgets the Accessibility permission on every update, because it ties the permission to the signature.

Repository secrets:

- `MACOS_CERTIFICATE`: the Developer ID Application certificate and key, exported as `.p12`, base64-encoded
- `MACOS_CERTIFICATE_PASSWORD`: the `.p12` password
- `MACOS_SIGN_IDENTITY`: the identity, such as `Developer ID Application: Name (TEAMID)`
- `APPLE_API_KEY`: the contents of an App Store Connect API key (`.p8`) with the Developer role
- `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`: that key's ID and issuer ID

### Windows signing

The release workflow signs through [SignPath Foundation](https://signpath.org), which signs open-source projects for free once they accept the project. Set the repository variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_POLICY_SLUG`, and the secret `SIGNPATH_API_TOKEN`. Until then the installers are unsigned, and SmartScreen warns before running them.

## Testing locally

- `changie batch auto --dry-run` previews the next release's notes.
- `bun scripts/package-macos.ts`, `bun scripts/package-linux.ts` and `bun scripts/package-windows.ts` build packages into `dist/`.
- `cargo xtask release-files 0.1.0 dist` writes the manifest and checksums for what's in `dist/`.
- To try an update end to end, build with `FULLPEDAL_UPDATE_URL` pointing at your own `latest.json` and `FULLPEDAL_UPDATE_KEY` set to your test public key.
