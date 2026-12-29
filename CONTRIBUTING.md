# Contributing to FullPedal

Thanks for helping. Bug reports, device support and fixes are all welcome.

## Setup

- Stable Rust, through [rustup](https://rustup.rs)
- [Bun](https://bun.sh) for the scripts in `scripts/`
- [changie](https://changie.dev) for changelog entries: `brew install changie` or `go install github.com/miniscruff/changie@latest`
- On Debian or Ubuntu, the build libraries: `bun scripts/linux-deps.ts`

Before you push:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask changes check
```

CI runs the same on macOS, Windows and Linux, plus `cargo deny` for licences and advisories.

## Changelog entries

Every change someone using FullPedal would notice gets an entry. Run `changie new`, pick a kind and write one line:

- Say what changed for the person using the app, not how the code changed: "Long press works on every pedal", not "Refactor gesture timer"
- Start with a capital letter and leave off the full stop
- Keep it to one line

Commit the file it writes in `.changes/unreleased/` with your change. Refactors, tests and docs need no entry; label the PR `no changelog`.

These entries become the release notes on GitHub and in the app's update screen.

## Releases

Entries merged into `master` collect in a release PR that a bot keeps up to date. Merging it tags the version, builds every package and publishes the release. Maintainers: see [docs/releasing.md](docs/releasing.md).

## Code layout

- `crates/fullpedal-core`: devices, config, the engine that turns pedal presses into actions, and input output for each OS
- `crates/fullpedal`: the menu bar and tray app and its settings window
- `crates/fullpedal-update`: update checks against the signed release manifest, and installing updates
- `xtask`: release tasks (`cargo xtask`)
- `scripts`: packaging and development scripts, run with Bun
- `packaging`: icons, the Windows installer and Linux desktop files

## Adding a pedal

Each model's protocol lives in its own module under `crates/fullpedal-core/src/device/`. Add the model to `Model`, with its USB vendor and product ids, which pedals it has and what it can do; the udev rules and settings pick it up from there. `Model::tested` says whether someone has tried it on the hardware. Please include a capture of the reports it sends (`FULLPEDAL_DEBUG=1` logs them).

## Sign-off

Sign off each commit to certify the [Developer Certificate of Origin](https://developercertificate.org): `git commit -s`. By contributing, you agree that your work is licensed under the [GPL-3.0-or-later](LICENSE).
