// Rebuilds and installs FullPedal.app, then runs it with its log in this terminal.
// Launching through `open` keeps the Accessibility grant on the app, not the terminal.
import { $ } from "bun";
import { homedir } from "node:os";
import "./lib";

const quit = () => $`pkill -x FullPedal`.nothrow().quiet();
await quit();
await $`bun scripts/bundle.ts`;
for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.on(signal, async () => {
    await quit();
    process.exit(130);
  });
}
const tty = (await $`ps -o tty= -p ${process.pid}`.nothrow().quiet().text()).trim();
const out = tty && tty !== "??" ? `/dev/${tty}` : "/dev/null";
await $`open -W --stdout ${out} --stderr ${out} --env FULLPEDAL_DEBUG=1 ${homedir()}/Applications/FullPedal.app`.nothrow();
await quit();
