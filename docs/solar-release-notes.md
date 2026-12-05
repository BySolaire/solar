# Solar

Solar is an open-source desktop app for working with coding agents, derived
from [MonoCode](https://github.com/hardbeat920/monocode) (MIT). Solar is MIT
licensed too: see `LICENSE` and `NOTICE`, also inside the app under
`Solar.app/Contents/Resources/licenses`.

## What's new

### Team screen
- A new **Team** screen (⇧⌘M, or Team in the sidebar) lists every Mono with
  its state, what it is doing and for how long, the ones that need you
  first. Rows hold still while the pointer or the keyboard is on them.
- **While you were away:** after 20 minutes in the background, idle or
  asleep, a summary of the decisions waiting for you, the failures and the
  finished work, each one a click (or Return) away.
- Right-click a row, or press the menu key or ⇧F10, for the Mono's menu.
  Its project shows only when your Monos work in more than one.

### Waiting for your input
- A Mono that waits for you wears one small **?** badge on its avatar, in
  the sidebar (open or folded), the Team screen, its page and its floating
  window, with the words "Waiting for your input".
- A permission request or a question no longer takes the keyboard while you
  type anywhere in the window: it is announced, and **⇧⌘E** (Ctrl+Shift+E
  elsewhere) takes you to it. The card shows the shortcut.
- The floating window is named after its Mono, and Esc closes it without
  stopping the Mono.

### Keyboard and VoiceOver
- Tab reaches the composer's +, model, access, Send and Stop, and Comment
  and Stage hunk in diffs, with one focus outline everywhere.
- Menus and lists read with the arrow keys; choice questions announce the
  selected option; tooltips open on keyboard focus and close with Esc.
- New **Reduce motion** setting; the end of a turn says how many files
  changed. The interface zoom now applies to every window.

### Light theme
- The light theme meets WCAG AA: text at 4.5:1 or more, controls and the
  focus outline (#7E7E7E) at 3:1, readable code in diffs and code blocks.

### Finish
- One radius, icon size and icon-button template across the app; aligned
  columns in the Team screen; the composer's text, buttons and the line
  below it on one axis; composer buttons show a fill only on hover, focus
  or while open.

### Security and dependencies
- Solar's database engine moves to SQLite 3.53 (RUSTSEC-2026-0459).
- Elsewhere in the repository: zip 9 (six RUSTSEC advisories) and no more
  rand 0.7 (RUSTSEC-2026-0097) in the legacy Tauri app, security updates for
  the mobile app, test tools and GitHub Actions. `cargo audit` now runs with
  no exceptions.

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
