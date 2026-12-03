#!/usr/bin/env python3
"""Measures Solar's performance budgets on Linux, under Xvfb, the same way every run.

    tests/perf/measure.py path/to/solar results.json [--runs 5] [--only reply,...]
        [--baseline path/to/main/solar main-results.json]

Each case runs RUNS times on fresh data; results.json keeps every run and the
median, which tests/perf/check.py compares with tests/perf/budgets.json.

With --baseline, main's build is measured in the same session, on the same
machine: for each case the two builds take turns (main then this build, then
this build then main...), so a slower or busier machine weighs on both alike.
check.py then compares this build's medians with main's.

Cases (see tests/perf/README.md):
  startup          launch to first presented frame (empty data)
  idle_mono        30 s at rest with one Mono's page open: CPU, memory
  reply            15 s while a scripted reply streams: main thread, draw times, memory
  ten_monos_idle   30 s at rest with 10 Monos on screen: CPU, memory
  ten_monos_reply  15 s of streaming with 10 Monos on screen: main thread, draw times

PERF_TEN_MONOS_KEYS (for example "ctrl+shift+m") is pressed after launch in the
two ten_monos cases, to measure them on another screen once it exists (Team).
Needs Xvfb, python3, libXtst. Software rendering (lavapipe) makes the CPU
total meaningless while drawing, so replies are judged on the main thread and
draw times, which depend on it much less.
"""
import argparse
import json
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
REPLAY = ROOT / "scripts/perf/fake-claude-stream.py"
XDRIVE = ROOT / "tests/visual/xdrive.py"
TICKS = os.sysconf("SC_CLK_TCK")
IDLE_SECONDS = 30
REPLY_SECONDS = 15


def cpu_ticks(pid, thread=None):
    """utime + stime of the whole process, or of one thread (the main thread's id is the pid)."""
    path = f"/proc/{pid}/task/{thread}/stat" if thread else f"/proc/{pid}/stat"
    fields = Path(path).read_text().rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])


class Cpu:
    """Main-thread and whole-process CPU over a window, in % of one core."""

    def __init__(self, pid):
        self.pid, self.began = pid, time.monotonic()
        self.main, self.total = cpu_ticks(pid, pid), cpu_ticks(pid)

    def read(self):
        wall = time.monotonic() - self.began
        return (100 * (cpu_ticks(self.pid, self.pid) - self.main) / TICKS / wall,
                100 * (cpu_ticks(self.pid) - self.total) / TICKS / wall)


def rss_mb(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            return int(line.split()[1]) / 1024
    return 0.0


class App:
    def __init__(self, binary, display, args=(), env=None):
        self.dir = Path(tempfile.mkdtemp(prefix="solar-perf."))
        for sub in ("home", "data", "project"):
            (self.dir / sub).mkdir()
        self.log = self.dir / "frames.log"
        environment = dict(os.environ)
        environment.update({
            "DISPLAY": display,
            "HOME": str(self.dir / "home"),
            "XDG_CONFIG_HOME": str(self.dir / "home/.config"),
            "XDG_DATA_HOME": str(self.dir / "home/.local/share"),
            "XDG_CACHE_HOME": str(self.dir / "home/.cache"),
            "SOLAR_NATIVE_DATA_DIR": str(self.dir / "data"),
            "SOLAR_FRAME_LOG": str(self.log),
            # The replayed Claude creates this file when its reply starts.
            "REPLAY_MARK": str(self.dir / "streaming"),
            "TZ": "UTC",
        })
        environment.update(env or {})
        self.started = time.monotonic()
        self.process = subprocess.Popen(
            [binary, "--dev-data", "--cwd", str(self.dir / "project"), *args],
            cwd=self.dir / "project", env=environment,
            stdout=open(self.dir / "app.log", "wb"), stderr=subprocess.STDOUT,
            start_new_session=True)

    @property
    def pid(self):
        return self.process.pid

    def wait_for(self, check, timeout, what):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RuntimeError(f"Solar exited while waiting for {what}; see {self.dir}/app.log")
            if check():
                return
            time.sleep(0.05)
        raise RuntimeError(f"Timed out waiting for {what}; see {self.dir}/app.log")

    def first_frame_ms(self):
        def found():
            return self.log.exists() and "first-frame ms=" in self.log.read_text()
        self.wait_for(found, 60, "the first frame")
        return int(re.search(r"first-frame ms=(\d+)", self.log.read_text()).group(1))

    def frame_lines(self):
        if not self.log.exists():
            return []
        return [line for line in self.log.read_text().splitlines() if " fps=" in line]

    def stop(self, keep=False):
        try:
            os.killpg(self.process.pid, signal.SIGTERM)
            self.process.wait(timeout=10)
        except (ProcessLookupError, subprocess.TimeoutExpired):
            try:
                os.killpg(self.process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        if not keep:
            shutil.rmtree(self.dir, ignore_errors=True)


def press(display, keys):
    if keys:
        env = dict(os.environ, DISPLAY=display)
        subprocess.run([sys.executable, str(XDRIVE), "focus", *[f"key:{k}" for k in keys.split()],
                        "park"], env=env, check=True)


def at_rest(app, seconds):
    """Main-thread CPU, whole-process CPU (% of one core) and memory over `seconds` at rest.

    Under software rendering the whole-process figure counts lavapipe's drawing
    threads, so any animation inflates it: it is kept for information only."""
    cpu = Cpu(app.pid)
    time.sleep(seconds)
    main, total = cpu.read()
    return {"main_cpu_pct": main, "process_cpu_pct": total, "rss_mb": rss_mb(app.pid)}


def while_streaming(app, seconds):
    """Main thread, draw times and memory from the frame log while a reply streams."""
    mark = app.dir / "streaming"
    app.wait_for(mark.exists, 90, "the reply to start")
    time.sleep(3)
    skip = len(app.frame_lines())
    cpu = Cpu(app.pid)
    peak = 0.0
    for _ in range(seconds):
        time.sleep(1)
        peak = max(peak, rss_mb(app.pid))
    main, _ = cpu.read()
    lines = app.frame_lines()[skip:]
    if not lines:
        raise RuntimeError("No frames were logged while the reply streamed")
    draws = [re.search(r"draw=([\d.]+)/([\d.]+)ms", line).groups() for line in lines]
    return {
        "main_pct": main,
        "draw_avg_ms": statistics.mean(float(avg) for avg, _ in draws),
        "draw_max_ms": max(float(peak_draw) for _, peak_draw in draws),
        "rss_mb": peak,
    }


def streaming_env():
    return {"SOLAR_CLAUDE_BINARY": str(REPLAY), "SOLAR_PERF_PROMPT": "stream",
            "REPLAY_SECONDS": str(REPLY_SECONDS + 30)}


def run_case(name, binary, display):
    keys = os.environ.get("PERF_TEN_MONOS_KEYS", "")
    if name == "startup":
        app = App(binary, display)
        try:
            return {"first_frame_ms": app.first_frame_ms()}
        finally:
            app.stop()
    if name in ("idle_mono", "ten_monos_idle"):
        args = ["--monos-fixture", "1", "--open-mono"] if name == "idle_mono" else ["--monos-fixture", "10"]
        app = App(binary, display, args)
        try:
            app.first_frame_ms()
            if name == "ten_monos_idle":
                press(display, keys)
            time.sleep(8)  # launch work and the first Mono's chat settle
            return at_rest(app, IDLE_SECONDS)
        finally:
            app.stop()
    if name in ("reply", "ten_monos_reply"):
        # With Monos in the data there is no first empty session for
        # SOLAR_PERF_PROMPT: the first Mono streams the reply instead.
        args = ([] if name == "reply"
                else ["--monos-fixture", "10", "--open-mono", "--mono-asks", "Stream a long reply."])
        app = App(binary, display, args, streaming_env())
        try:
            app.first_frame_ms()
            if name == "ten_monos_reply":
                press(display, keys)
            return while_streaming(app, REPLY_SECONDS)
        finally:
            app.stop()
    raise ValueError(name)


CASES = ["startup", "idle_mono", "reply", "ten_monos_idle", "ten_monos_reply"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary")
    parser.add_argument("output")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--only", default=",".join(CASES))
    parser.add_argument("--display", default=os.environ.get("PERF_DISPLAY", ":96"))
    parser.add_argument("--baseline", nargs=2, metavar=("MAIN_BINARY", "MAIN_OUTPUT"))
    options = parser.parse_args()
    builds = {"this build": (str(Path(options.binary).resolve()), Path(options.output))}
    if options.baseline:
        builds["main"] = (str(Path(options.baseline[0]).resolve()), Path(options.baseline[1]))
    names = list(builds)

    xvfb = subprocess.Popen(["Xvfb", options.display, "-screen", "0", "1512x982x24", "-nolisten", "tcp"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    results = {name: {"runs": {}, "median": {}} for name in names}
    try:
        for case in options.only.split(","):
            runs = {name: [] for name in names}
            for n in range(options.runs):
                # Alternate who goes first, so drift during the job is shared.
                for name in names if n % 2 else reversed(names):
                    values = run_case(case, builds[name][0], options.display)
                    label = f" ({name})" if len(names) > 1 else ""
                    print(f"{case} run {n + 1}{label}: "
                          + ", ".join(f"{k}={v:.2f}" for k, v in values.items()), flush=True)
                    runs[name].append(values)
            for name in names:
                results[name]["runs"][case] = runs[name]
                for key in runs[name][0]:
                    results[name]["median"][f"{case}.{key}"] = statistics.median(
                        r[key] for r in runs[name])
    finally:
        xvfb.terminate()
    for name in names:
        builds[name][1].write_text(json.dumps(results[name], indent=2) + "\n")
        print(f"{name}: " + json.dumps(results[name]["median"], indent=2))


if __name__ == "__main__":
    main()
