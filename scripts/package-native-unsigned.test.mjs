import assert from "node:assert/strict";
import { access, chmod, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { packageNative } from "./package-native.mjs";

test(
  "an unsigned Mac release signs ad hoc, checks the signature and never notarizes",
  { skip: process.platform === "win32" },
  async (t) => {
    const directory = await mkdtemp(join(tmpdir(), "solar-unsigned-"));
    t.after(() => rm(directory, { recursive: true, force: true }));
    const bin = join(directory, "tools");
    const release = join(directory, "target/release");
    await mkdir(bin);
    await mkdir(release, { recursive: true });
    const binary = join(release, "solar");
    await writeFile(binary, "#!/bin/sh\nprintf 'Solar 0.17.0-preview.1\\n'\n");
    await chmod(binary, 0o755);
    const calls = join(directory, "calls.log");
    const fakeTool = `#!/usr/bin/env node
const fs = require('node:fs');
const path = require('node:path');
const name = path.basename(process.argv[1]);
const args = process.argv.slice(2);
fs.appendFileSync(process.env.UNSIGNED_TEST_CALLS, name + ' ' + args.join(' ') + '\\n');
if (name === 'uname') console.log('Darwin');
if (name === 'lipo') console.log('arm64');
if (name === 'ditto') fs.cpSync(args[0], args[1], { recursive: true });
if (name === 'tar') fs.writeFileSync(args[1], 'archive');
if (name === 'hdiutil') fs.writeFileSync(args.at(-1), 'dmg');
if (name === 'xcrun' || name === 'spctl') process.exit(1);
`;
    for (const name of ["uname", "lipo", "codesign", "spctl", "ditto", "tar", "hdiutil", "xcrun"]) {
      await writeFile(join(bin, name), fakeTool);
      await chmod(join(bin, name), 0o755);
    }
    const overrides = {
      PATH: `${bin}${delimiter}${process.env.PATH}`,
      SOLAR_UNSIGNED: "1",
      APPLE_SIGNING_IDENTITY: "",
      UNSIGNED_TEST_CALLS: calls,
    };
    const original = Object.fromEntries(Object.keys(overrides).map((key) => [key, process.env[key]]));
    t.after(() => {
      for (const [key, value] of Object.entries(original)) {
        if (value === undefined) delete process.env[key];
        else process.env[key] = value;
      }
    });
    Object.assign(process.env, overrides);
    const out = join(directory, "output");
    const artifacts = await packageNative({ kind: "macos", binary, out, version: "0.17.0-preview.1", arch: "aarch64" });
    assert.ok(artifacts.some((a) => !a.target && a.filename.endsWith(".dmg")));
    for (const artifact of artifacts) await access(join(out, artifact.filename));
    const log = await readFile(calls, "utf8");
    assert.match(log, /^codesign --force --sign - /m, "signed ad hoc");
    assert.match(log, /^codesign --verify --deep --strict /m, "signature checked");
    assert.doesNotMatch(log, /^xcrun /m, "no notarization");
    assert.doesNotMatch(log, /^spctl /m, "no Gatekeeper assessment");
  },
);
