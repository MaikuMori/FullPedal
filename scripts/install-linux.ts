// Builds FullPedal and installs it for the current user, with its launcher entry and icon.
// Pass --rules to also install the udev rules that give it the pedal and /dev/uinput (sudo).
import { $ } from "bun";
import { chmod, cp, mkdir } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname } from "node:path";
import "./lib";

await $`cargo build --release -p fullpedal`;

const bin = process.env.XDG_BIN_HOME ?? `${homedir()}/.local/bin`;
const data = process.env.XDG_DATA_HOME ?? `${homedir()}/.local/share`;
const install = async (from: string, to: string, mode: number) => {
  await mkdir(dirname(to), { recursive: true });
  await cp(from, to);
  await chmod(to, mode);
};
await install("target/release/fullpedal", `${bin}/fullpedal`, 0o755);
await install("packaging/icons/fullpedal.svg", `${data}/icons/hicolor/scalable/apps/fullpedal.svg`, 0o644);
const desktop = (await Bun.file("packaging/linux/fullpedal.desktop").text()).replace(
  /^Exec=.*$/m,
  `Exec=${bin}/fullpedal`,
);
await Bun.write(`${data}/applications/fullpedal.desktop`, desktop);
console.log(`Installed ${bin}/fullpedal`);

if (process.argv.includes("--rules")) {
  await $`sudo ${bin}/fullpedal --install-udev-rules`;
  console.log("Installed udev rules");
}
