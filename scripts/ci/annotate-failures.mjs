#!/usr/bin/env node
// Turns the failures found in CI step logs into GitHub annotations and a job
// summary. Annotations are public on a public repository, while raw job logs
// need admin rights, so this is what lets anyone read why a job failed.
//
//   node scripts/ci/annotate-failures.mjs <log or directory of *.log>...
//
// It recognises rustc/clippy diagnostics, `cargo test` failures and vitest
// failures. With nothing recognised, it reports the tail of each log.
import { appendFileSync, readdirSync, readFileSync, statSync } from "node:fs";
import { basename, join } from "node:path";

const MAX_ANNOTATIONS = 10; // GitHub keeps at most 10 error annotations per step.
const MAX_MESSAGE = 4000;

const escapeData = (s) =>
  s.replace(/%/g, "%25").replace(/\r/g, "%0D").replace(/\n/g, "%0A");
const escapeProp = (s) => escapeData(s).replace(/:/g, "%3A").replace(/,/g, "%2C");
const stripAnsi = (s) => s.replace(/\u001b\[[0-9;]*[A-Za-z]/g, "");

function logsFrom(args) {
  const files = [];
  for (const arg of args) {
    let stat;
    try {
      stat = statSync(arg);
    } catch {
      continue;
    }
    if (stat.isDirectory()) {
      for (const name of readdirSync(arg).sort()) {
        if (name.endsWith(".log")) files.push(join(arg, name));
      }
    } else {
      files.push(arg);
    }
  }
  return files;
}

// Annotations need a path relative to the repository, with forward slashes.
function repoPath(file) {
  if (!file) return file;
  let path = file.replace(/\\/g, "/");
  const root = (process.env.GITHUB_WORKSPACE || "").replace(/\\/g, "/").replace(/\/$/, "");
  if (root && path.startsWith(`${root}/`)) path = path.slice(root.length + 1);
  return path;
}

export function findFailures(text) {
  const lines = stripAnsi(text).split(/\r?\n/);
  const found = [];

  // rustc / clippy: "error: message" or "error[E0425]: message", then " --> file:line:col".
  for (let i = 0; i < lines.length; i++) {
    const head = /^error(\[[A-Z0-9]+\])?: (.*)$/.exec(lines[i]);
    if (!head) continue;
    const message = head[2];
    if (/^(could not compile|aborting due to|test failed|build failed|failed to run custom build command|linking with)/.test(message)) {
      continue;
    }
    let file;
    let line;
    for (let j = i + 1; j < Math.min(i + 4, lines.length); j++) {
      const loc = /^\s*--> ((?:[A-Za-z]:)?[^:]+):(\d+):\d+/.exec(lines[j]);
      if (loc) {
        file = loc[1];
        line = Number(loc[2]);
        break;
      }
    }
    found.push({
      kind: "rust",
      title: `Rust: ${message}`.slice(0, 200),
      message: lines.slice(i, i + 12).join("\n"),
      file,
      line,
    });
  }

  // cargo test: "---- name stdout ----" then a "panicked at file:line:col:" line and its message.
  for (let i = 0; i < lines.length; i++) {
    const head = /^---- (.+) stdout ----$/.exec(lines[i]);
    if (!head) continue;
    const body = [];
    let file;
    let line;
    for (let j = i + 1; j < lines.length && !/^---- .+ stdout ----$/.test(lines[j]) && lines[j] !== "failures:"; j++) {
      body.push(lines[j]);
      const at = /panicked at ((?:[A-Za-z]:)?[^:]+):(\d+):\d+:?/.exec(lines[j]);
      if (at && !file) {
        file = at[1];
        line = Number(at[2]);
      }
    }
    found.push({
      kind: "test",
      title: `Test failed: ${head[1]}`.slice(0, 200),
      message: body.filter((l) => l.trim() && !l.startsWith("note: run with")).slice(0, 12).join("\n"),
      file,
      line,
    });
  }

  // vitest: " FAIL  path > suite > test" then the assertion.
  for (let i = 0; i < lines.length; i++) {
    const head = /^ FAIL {2}(\S+) > (.+)$/.exec(lines[i]);
    if (!head) continue;
    const loc = lines.slice(i, i + 15).map((l) => /❯ (\S+):(\d+):\d+/.exec(l)).find(Boolean);
    found.push({
      kind: "test",
      title: `Test failed: ${head[1]} > ${head[2]}`.slice(0, 200),
      message: lines.slice(i + 1, i + 8).join("\n"),
      file: loc ? loc[1] : head[1],
      line: loc ? Number(loc[2]) : undefined,
    });
  }

  // Keep one entry per title (vitest prints each failure twice).
  const seen = new Set();
  return found.filter((f) => (seen.has(f.title) ? false : seen.add(f.title)));
}

function main() {
  const files = logsFrom(process.argv.slice(2));
  const summary = [];
  let emitted = 0;
  for (const file of files) {
    const text = readFileSync(file, "utf8");
    const failures = findFailures(text);
    const step = basename(file, ".log");
    if (failures.length === 0) {
      const tail = stripAnsi(text).trimEnd().split(/\r?\n/).slice(-30).join("\n");
      if (!tail) continue;
      // Logs of steps that passed are skipped: only a tail that ends on a
      // failure marker is reported.
      if (!/^(error\b|FAIL\b)|test result: FAILED|npm ERR!|exit code [1-9]|Error:/m.test(tail)) continue;
      failures.push({ kind: "other", title: `${step}: end of log`, message: tail });
    }
    summary.push(`### ${step}`, "");
    for (const f of failures) summary.push(`- ${f.title}${f.file ? ` (\`${f.file}${f.line ? `:${f.line}` : ""}\`)` : ""}`);
    summary.push("");
    // With too many failures, the last annotation slot lists all their names.
    const room = failures.length > MAX_ANNOTATIONS - emitted ? MAX_ANNOTATIONS - emitted - 1 : failures.length;
    for (const f of failures.slice(0, Math.max(0, room))) {
      const props = [`title=${escapeProp(f.title)}`];
      if (f.file) props.push(`file=${escapeProp(repoPath(f.file))}`);
      if (f.line) props.push(`line=${f.line}`);
      console.log(`::error ${props.join(",")}::${escapeData(f.message.slice(0, MAX_MESSAGE) || f.title)}`);
      emitted++;
    }
    if (room < failures.length && emitted < MAX_ANNOTATIONS) {
      const names = failures.map((f) => f.title).join("\n");
      console.log(`::error title=${escapeProp(`${step}: ${failures.length} failures`)}::${escapeData(names.slice(0, MAX_MESSAGE))}`);
    }
  }
  if (process.env.GITHUB_STEP_SUMMARY && summary.length) {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, ["## Failures", "", ...summary].join("\n") + "\n");
  }
}

if (import.meta.url === `file://${process.argv[1]}` || process.argv[1]?.endsWith("annotate-failures.mjs")) {
  main();
}
