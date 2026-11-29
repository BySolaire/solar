# Solar

Solar is an open-source desktop app for working with coding agents, derived
from [MonoCode](https://github.com/hardbeat920/monocode) (MIT). Solar is MIT
licensed too: see `LICENSE` and `NOTICE`, also inside the app under
`Solar.app/Contents/Resources/licenses`.

## What's new

<!-- Replace with this release's changes before publishing. -->

## Download

- **Apple Silicon Macs (M1 and later):** `Solar_<version>_aarch64.dmg`
- **Intel Macs:** `Solar_<version>_x64.dmg`, when this release includes it.
- `SHA256SUMS.txt`: check a download with `shasum -a 256 Solar_*.dmg`.

## Opening Solar the first time

Solar is not signed with an Apple Developer ID, so macOS asks you to confirm
the first launch. Do this once:

**macOS 15 (Sequoia) and later**
1. Open the `.dmg` and drag Solar into Applications.
2. Double-click Solar. macOS says it can't verify the app: click **Done**
   (not "Move to Trash").
3. Open **System Settings → Privacy & Security**, scroll to **Security** and
   click **Open Anyway** next to Solar.
4. Confirm, with your password if asked. Solar then opens normally.

**macOS 14 and earlier**
Control-click (or right-click) Solar in Applications, choose **Open**, then
**Open** again.

**From Terminal (advanced)**
`xattr -dr com.apple.quarantine /Applications/Solar.app`

Automatic updates are not available in this build: download new versions
from this page.
