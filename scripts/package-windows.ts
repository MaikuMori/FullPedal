// Builds the per-user installer with Inno Setup from target/release/fullpedal.exe.
// Builds the executable first unless --no-build is passed, for when it was signed in between.
import { $ } from "bun";
import { existsSync } from "node:fs";
import { arch as nodeArch } from "node:os";
import { resolve } from "node:path";
import { notices, root, version } from "./lib";

if (!process.argv.includes("--no-build")) {
  await $`cargo build --release --locked -p fullpedal`;
}
const v = await version();
const arch = nodeArch() === "arm64" ? "arm64" : "x64";
const notice = await notices(`${root}/target`);
const exe = resolve(root, "target/release/fullpedal.exe");

const iscc =
  Bun.which("iscc") ??
  [process.env["ProgramFiles(x86)"], process.env.ProgramFiles, process.env.LOCALAPPDATA + "\\Programs"]
    .map((dir) => `${dir}\\Inno Setup 6\\ISCC.exe`)
    .find((path) => existsSync(path));
if (!iscc) throw new Error("Inno Setup 6 isn't installed");

await $`${iscc} /DVersion=${v} /DArch=${arch} /DExe=${exe} /DNotices=${notice} packaging/windows/fullpedal.iss`;
console.log(`Wrote dist/FullPedal-${v}-windows-${arch}-setup.exe`);
