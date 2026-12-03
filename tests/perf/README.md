# Performance budgets

`measure.py` runs a release build of Solar under Xvfb, five times per case on
fresh data, and keeps the median. `check.py` compares the medians with
`budgets.json` and with main's last medians. Both run in the **Screens and
performance (Linux)** job of *Solar Preview*.

| Case | What it measures |
|---|---|
| `startup` | Launch to the first presented frame, empty data (`first-frame ms=` in `SOLAR_FRAME_LOG`) |
| `idle_mono` | 30 s at rest with a Mono's page open: main thread CPU (% of one core), memory (RSS) |
| `reply` | 15 s while `scripts/perf/fake-claude-stream.py` streams a reply: main thread busy, average and slowest draw, peak memory |
| `ten_monos_idle` | 30 s at rest with 10 Monos on screen (`--monos-fixture 10`): main thread CPU, memory |
| `ten_monos_reply` | 15 s of streaming with 10 Monos on screen: main thread busy, slowest draw |

## The rule

A metric fails when:

1. its median is over its budget (`max` in `budgets.json`), or
2. it is more than 25 % above main's median, and the rise is at least the
   metric's `floor` (so 0.4 % → 0.6 % CPU is not a regression, but 1.7 % →
   2.3 % is).

Main's medians come from the last run of this job on main, kept in the
GitHub Actions cache (`perf-main-…`). Until main has run it once, only the
budgets apply, and the summary says so.

A metric with `"enforce": false` is reported (a *watch* line in the table
and a warning annotation) but does not fail the job.

## The 10 Monos case and the Team screen

The Team screen must keep 10 avatars at 28 pt under the same budgets: main
thread ≤ 15 % during a reply and ≤ 3 % at rest. Today the case shows the 10
Monos in the sidebar, and is not enforced yet: at rest their animated avatars
already keep the main thread near 5 %, against under 1 % with one Mono. The
Team screen's branch:

1. sets `PERF_TEN_MONOS_KEYS` in the job to the screen's shortcut (for example
   `ctrl+shift+m`), so the two `ten_monos` cases measure it;
2. sets `enforce` to `true` for the four `ten_monos` metrics.

## Reading a failure

- The notice *Performance medians* (public, no sign-in needed) lists every
  median of the run.
- The run's summary page (signed-in users) has the table *Performance budgets*: this run's
  median, main's, the budget, and why a metric failed.
- Each failure is an annotation on `tests/perf/budgets.json`.
- Every run of every case is in `perf.json`, in the `screens-perf` artifact.

## Limits

- GitHub's machines are shared and draw in software (lavapipe), whose own
  threads cost far more than the Mac's GPU. Every CPU figure is therefore
  the main thread's; the whole process is kept in `perf.json`
  (`process_cpu_pct`) for information only. The budgets come from the build server's figures
  (`12-tests/etat-des-lieux-technique`); recalibrate them after two weeks of
  runs on main.
- The real figures are the Mac's: measure each release candidate there with
  `scripts/perf/frame-run.sh`.

Run locally:

```sh
python3 tests/perf/measure.py crates/solar/target/release/solar /tmp/perf.json
python3 tests/perf/check.py /tmp/perf.json
```
