# Screen comparison

Solar's key screens, captured on Linux the same way every run and compared
with approved references. Free tools only: Xvfb, Mesa's software Vulkan
(lavapipe), ImageMagick and libfaketime.

| Reference (`linux/`) | Screen |
|---|---|
| `session.png` | A session with one finished reply, sidebar open |
| `session-barre-repliee.png` | The same session, sidebar collapsed into icons |
| `attente-barre-ouverte.png` | A Mono that asked a question and waits, sidebar open |
| `attente-barre-repliee.png` | The same, sidebar collapsed |
| `reglages.png` | Settings |

## How a run is made the same every time

- Fresh data in a temporary folder, a fixed project path (its icon colour
  derives from it) and a fixed screen (1512×982).
- A scripted Claude (`fake-claude-visual.py`): one short Markdown reply, or a
  question when the message says "Ask me".
- Monos come from `--monos-fixture N --open-mono --mono-asks TEXT`, which
  only write into `--dev-data`.
- `SOLAR_REDUCE_MOTION=1`, and a wall clock that always starts at
  2026-06-01 10:00 UTC (libfaketime), so times in the app do not change.
- The pointer rests outside the window, so nothing shows a hover state.

Two runs on the same machine give identical pixels.

## Reading a failure

The **Screens and performance (Linux)** job of *Solar Preview* fails, and:

- the notice *Screen comparison* (public, no sign-in needed) lists each
  screen's count of differing pixels;
- the run's summary page (signed-in users) has the table *Screen comparison*: each screen,
  how many pixels differ, and the box (`x,y width×height`) around the changes;
- each failing screen is an annotation on `tests/visual/linux/NAME.png`;
- the `screens-perf` artifact (visible to signed-in GitHub users) holds the
  captures and `diff/NAME-diff.png`, the changes in red over the reference.

A screen fails when more than `VISUAL_MAX_PIXELS` (60) pixels differ by more
than `VISUAL_FUZZ` (4 %), or when a screen has no reference.

## Changing a reference

A failure is either a regression to fix, or an intended change. For an
intended change, the new capture replaces the reference **only after Creative
Direction has approved it**, in the same commit as the change:

```sh
cargo build --manifest-path crates/solar/Cargo.toml -p solar --release
tests/visual/capture.sh crates/solar/target/release/solar /tmp/screens
cp /tmp/screens/NAME.png tests/visual/linux/   # the approved screens only
```

A new screen is added to `capture.sh` and gets its reference the same way.

## Limits

- This is Linux rendering, not the Mac's: no glass, different font smoothing.
  It catches layout, colour and missing-element regressions, not the finer
  points of macOS rendering.
- The references were made on the build server (Ubuntu, Mesa lavapipe); the
  job runs on GitHub's `ubuntu-24.04`. The fuzz absorbs the small rendering
  differences between the two.
