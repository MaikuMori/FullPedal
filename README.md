# FullPedal

Foot pedals for every app. FullPedal maps each pedal to a key, a shortcut, text, a macro, a mouse button, scrolling, media keys, an app or a command, with a profile for each app. It lives in the menu bar on macOS and in the tray on Windows and Linux.

It talks to the pedal directly, without the vendor's software.

https://github.com/user-attachments/assets/405ebc6e-87de-4287-b37f-91d82ea61baf

## Supported pedals

| Pedal | Tested |
| --- | --- |
| Elgato Stream Deck Pedal | Yes |
| VEC Infinity IN-USB-1, IN-USB-2, IN-USB-3 | Not yet |
| Philips ACC2310, ACC2320, ACC2330 | Not yet |
| Olympus and OM System RS27, RS28, RS31 | Not yet |

Support for the untested pedals is built from published protocol details, without the hardware to try it on. If you have one, please [say how it goes](https://github.com/MaikuMori/FullPedal/issues), with the reports it sends if a pedal is wrong: see [Adding a pedal](CONTRIBUTING.md#adding-a-pedal).

- **Philips ACC2310 and ACC2320:** set the switch underneath to N. Choose which of the two you have in Settings, Device.
- **Olympus and OM System:** use the pedal's default mode, not keyboard mode; Olympus's Foot Switch Configuration Tool switches between them. The RS31's top pedal is a guess and may do nothing. If left and right are the wrong way round, swap them in Settings, Device. On Linux, if you installed the udev rules by hand, plug it in again, or its pedals also click the mouse.

## Features

- Hold, tap, toggle or repeat any key combination
- Type text, run macros of keys, text and delays, click or scroll the mouse, control media
- Open apps, files, folders and links, or run a shell command
- Double tap, long press and layer actions on every pedal
- Profiles that switch with the front app
- Sensitivity and the status light, set from the app, on pedals that have them
- Signed updates that show what changed before you install them

## Install

Download the latest release from [Releases](https://github.com/MaikuMori/FullPedal/releases/latest).

**macOS 13 or later:** open the `.dmg` and drag FullPedal to Applications. Releases aren't notarized yet, so macOS blocks the first launch: open System Settings, Privacy & Security, and click Open Anyway. Then let FullPedal send keys to other apps. On macOS 27.3 or later, open Privacy & Security, System & App Protection Override, add FullPedal with the + button and choose Override System Protections. On earlier versions, allow it under Privacy & Security, Accessibility. Every update needs that permission again: FullPedal clears its old entry when it updates itself, and if you replace the app by hand, remove FullPedal from the list before adding it again.

**Windows 10 or later:** run the `-setup.exe` for your processor (x64 or ARM64). It installs for your user only, without an administrator prompt. The installers aren't signed yet, so SmartScreen warns first: choose More info, then Run anyway.

**Linux:** choose one:

- The `.AppImage`. Make it executable and run it. The first time, choose Allow Input Access from the tray menu to install the udev rules that give FullPedal the pedal and the virtual keyboard. It updates itself.
- The `.deb`, which installs the udev rules itself. Update it through your package manager.
- The `.tar.gz`, to install by hand. From the extracted folder:

  ```sh
  install -Dm755 fullpedal ~/.local/bin/fullpedal
  install -Dm644 fullpedal.desktop ~/.local/share/applications/fullpedal.desktop
  install -Dm644 fullpedal.svg ~/.local/share/icons/hicolor/scalable/apps/fullpedal.svg
  ```

  Then start FullPedal and choose Allow Input Access from the tray menu, or install the udev rules yourself:

  ```sh
  sudo install -Dm644 70-fullpedal.rules /etc/udev/rules.d/70-fullpedal.rules
  echo uinput | sudo tee /etc/modules-load.d/fullpedal.conf
  sudo modprobe uinput
  sudo udevadm control --reload-rules
  sudo udevadm trigger --action=change --subsystem-match=misc --subsystem-match=hidraw
  ```

FullPedal needs a tray that supports StatusNotifierItem. GNOME needs the AppIndicator extension.

## Verify a download

Every release lists its files in `SHA256SUMS`, signed with the minisign key in [`crates/fullpedal-update/keys/release.pub`](crates/fullpedal-update/keys/release.pub):

```sh
minisign -Vm SHA256SUMS -p release.pub
sha256sum --check --ignore-missing SHA256SUMS
```

GitHub also attests where each file was built:

```sh
gh attestation verify FullPedal-0.1.0-macos.dmg --repo MaikuMori/FullPedal
```

The app checks the same signature before it installs an update.

## Build from source

You need stable Rust and, for the packaging scripts, [Bun](https://bun.sh).

```sh
cargo run -p fullpedal
```

- **macOS:** `bun scripts/run.ts` builds the app bundle, installs it into `~/Applications` and shows its log. The permission to send keys (Accessibility, or System & App Protection Override on macOS 27.3 or later) belongs to the app bundle, so a plain `cargo run` from a terminal asks for it on behalf of the terminal.
- **Linux:** install the build dependencies with `bun scripts/linux-deps.ts` (Debian and Ubuntu), then `bun scripts/install-linux.ts --rules` installs FullPedal for your user, with its udev rules.

### Packaging for a distribution

Set `FULLPEDAL_UPDATE_EXPLANATION` when building, for example `FULLPEDAL_UPDATE_EXPLANATION="Updates come from your package manager."`. FullPedal then never checks for updates and shows that sentence instead.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems as described in [SECURITY.md](SECURITY.md).

## Licence

Copyright © 2026 Miks Kalnins. FullPedal is free software under the [GNU General Public License, version 3 or later](LICENSE), and comes with no warranty. Third-party licences ship with each release as `THIRD-PARTY-NOTICES.html`.

FullPedal is an independent open-source project, not affiliated with, endorsed by or sponsored by any pedal maker. Elgato and Stream Deck are trademarks of Corsair Memory, Inc. Other product names belong to their owners and are used only to identify compatible hardware. The Stream Deck Pedal's protocol was worked out by observing its USB traffic, the others' from published descriptions.
