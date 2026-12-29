// Builds FullPedal.app and installs it into ~/Applications.
import { $ } from "bun";
import { cp, mkdir, rm } from "node:fs/promises";
import { homedir } from "node:os";
import "./lib";
import { assembleApp } from "./macos-app";

await $`cargo build --release -p fullpedal`;
const app = await assembleApp("target/release/fullpedal", "target/release");

// Accessibility grants follow the signature: a stable identity keeps them across rebuilds.
const identity =
  process.env.FULLPEDAL_SIGN_IDENTITY ??
  (await $`security find-identity -v -p codesigning`.nothrow().quiet().text()).match(
    /^\s*\d+\) ([0-9A-F]{40}) "Apple Development: /m,
  )?.[1] ??
  "-";
const signed = await $`codesign --force --sign ${identity} ${app}`.nothrow().quiet();
if (signed.exitCode !== 0) await $`codesign --force --sign - ${app}`.nothrow().quiet();

const target = `${homedir()}/Applications/FullPedal.app`;
await mkdir(`${homedir()}/Applications`, { recursive: true });
await rm(target, { recursive: true, force: true });
await cp(app, target, { recursive: true, verbatimSymlinks: true });
console.log(`Installed ${target}`);
