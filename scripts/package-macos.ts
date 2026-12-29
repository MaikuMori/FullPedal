// Builds the universal app and packs it for release: a zip the updater installs and a dmg.
//
// Signs with Developer ID when MACOS_SIGN_IDENTITY is set, and notarizes when the App Store
// Connect API key is set too (APPLE_API_KEY: path to the .p8, APPLE_API_KEY_ID,
// APPLE_API_ISSUER). Otherwise the app is signed ad hoc and only updates by hand.
import { $ } from "bun";
import { cp, mkdir, rm, symlink } from "node:fs/promises";
import { resolve } from "node:path";
import { notices, root, version } from "./lib";
import { assembleApp } from "./macos-app";

const out = resolve(root, process.argv[2] ?? "dist");
const v = await version();
const stage = `${root}/target/package-macos`;
await rm(stage, { recursive: true, force: true });
await mkdir(stage, { recursive: true });
await mkdir(out, { recursive: true });

const targets = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
for (const target of targets) {
  await $`cargo build --release --locked -p fullpedal --target ${target}`;
}
const binaries = targets.map((t) => `target/${t}/release/fullpedal`);
await $`lipo -create -output ${stage}/fullpedal ${binaries}`;
const app = await assembleApp(`${stage}/fullpedal`, stage, await notices(stage));

const identity = process.env.MACOS_SIGN_IDENTITY || "-";
const developerId = identity !== "-";
if (developerId) {
  await $`codesign --force --options runtime --timestamp --sign ${identity} ${app}`;
} else {
  await $`codesign --force --sign - ${app}`;
}
await $`codesign --verify --strict --verbose=2 ${app}`;

const { APPLE_API_KEY, APPLE_API_KEY_ID, APPLE_API_ISSUER } = process.env;
const notarizing = developerId && !!APPLE_API_KEY;
const notarize = (path: string) =>
  $`xcrun notarytool submit ${path} --key ${APPLE_API_KEY!} --key-id ${APPLE_API_KEY_ID!} --issuer ${APPLE_API_ISSUER!} --wait --timeout 30m`;

if (notarizing) {
  await $`ditto -c -k --keepParent ${app} ${stage}/notarize.zip`;
  await notarize(`${stage}/notarize.zip`);
  await $`xcrun stapler staple ${app}`;
}
const zip = `${out}/FullPedal-${v}-macos.zip`;
await $`ditto -c -k --norsrc --keepParent ${app} ${zip}`.env({ ...process.env, COPYFILE_DISABLE: "1" });

const dmg = `${out}/FullPedal-${v}-macos.dmg`;
await mkdir(`${stage}/dmg`);
await cp(app, `${stage}/dmg/FullPedal.app`, { recursive: true, verbatimSymlinks: true });
await symlink("/Applications", `${stage}/dmg/Applications`);
await $`hdiutil create -volname FullPedal -srcfolder ${stage}/dmg -fs HFS+ -format UDZO -ov ${dmg}`;
if (developerId) await $`codesign --force --timestamp --sign ${identity} ${dmg}`;
if (notarizing) {
  await notarize(dmg);
  await $`xcrun stapler staple ${dmg}`;
}
console.log(`Wrote ${zip} and ${dmg}`);
