// Installs the system libraries FullPedal builds against on Debian and Ubuntu, plus any
// packages named on the command line.
import { $ } from "bun";

const packages = [
  "pkg-config",
  "libudev-dev",
  "libxkbcommon-dev",
  "libxkbcommon-x11-dev",
  "libwayland-dev",
  "libfontconfig-dev",
  "libfreetype-dev",
  ...process.argv.slice(2),
];
const sudo = process.getuid?.() === 0 ? [] : ["sudo"];
await $`${sudo} apt-get update`;
await $`${sudo} apt-get install -y --no-install-recommends ${packages}`;
