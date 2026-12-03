#!/usr/bin/env python3
"""Compares tests/perf/measure.py medians with the budgets and with main.

    tests/perf/check.py results.json [main-results.json]

A metric fails when its median is over its budget (`max`), or when it is more
than 25 % above main's median and the rise is at least its `floor`. Main's
medians come from the same job (measure.py --baseline), on the same machine. Prints a
table, writes it to $GITHUB_STEP_SUMMARY when set, and turns each failure into
a public annotation. Exits 1 when anything fails.
"""
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    results = json.loads(Path(sys.argv[1]).read_text())["median"]
    main_path = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    baseline = (json.loads(main_path.read_text())["median"]
                if main_path and main_path.exists() else {})
    budgets = json.loads((HERE / "budgets.json").read_text())
    relative = budgets["relative_limit"]

    rows, failures, watched = [], [], []
    for key, budget in budgets["metrics"].items():
        if key not in results:
            rows.append((budget["label"], "not measured", "", f"≤ {budget['max']:g}", "—"))
            continue
        value = results[key]
        verdict, reasons = "ok", []
        if value > budget["max"]:
            reasons.append(f"over its budget of {budget['max']:g}")
        before = baseline.get(key)
        if before is not None and value > before * relative and value - before >= budget["floor"]:
            reasons.append(f"{100 * (value / before - 1):.0f} % above main ({before:.2f})")
        if reasons and budget.get("enforce", True):
            verdict = "FAIL: " + "; ".join(reasons)
            failures.append(f"{budget['label']}: {value:.2f}, " + "; ".join(reasons))
        elif reasons:
            verdict = "watch (not enforced yet): " + "; ".join(reasons)
            watched.append(f"{budget['label']}: {value:.2f}, " + "; ".join(reasons))
        rows.append((budget["label"], f"{value:.2f}",
                     f"{before:.2f}" if before is not None else "not measured",
                     f"≤ {budget['max']:g}", verdict))

    table = ["| Metric | This build (median) | main, same machine (median) | Budget | Result |",
             "|---|---|---|---|---|"]
    table += [f"| {' | '.join(row)} |" for row in rows]
    note = ("Fails over the budget, or more than 25 % above main's median, measured in the "
            "same job on the same machine, when the rise is at least the metric's floor "
            "(tests/perf/budgets.json).")
    text = "\n".join(["## Performance budgets (Linux, Xvfb)", "", *table, "", note, ""])
    print(text)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a") as out:
            out.write(text + "\n")
    if os.environ.get("GITHUB_ACTIONS"):
        for failure in failures:
            print(f"::error file=tests/perf/budgets.json,title=Performance budget::{failure}")
        for item in watched:
            print(f"::warning file=tests/perf/budgets.json,title=Performance budget (not enforced yet)::{item}")
        # Job summaries are only shown to signed-in users; annotations are public.
        medians = ", ".join(f"{key} {results[key]:.2f}" for key in budgets["metrics"] if key in results)
        print(f"::notice title=Performance medians::{medians}")
        if baseline:
            before = ", ".join(f"{key} {baseline[key]:.2f}" for key in budgets["metrics"] if key in baseline)
            print(f"::notice title=Performance medians of main (same machine)::{before}")
        else:
            print("::notice file=tests/perf/budgets.json,title=Performance budget::"
                  "main was not measured in this job (a run on main itself): only the budgets were checked.")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
