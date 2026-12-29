// Assembles FullPedal.app around a built binary.
import { chmod, cp, mkdir, rm } from "node:fs/promises";
import { version } from "./lib";

export async function assembleApp(binary: string, dir: string, notices?: string) {
  const app = `${dir}/FullPedal.app`;
  const v = await version();
  await rm(app, { recursive: true, force: true });
  await mkdir(`${app}/Contents/MacOS`, { recursive: true });
  await mkdir(`${app}/Contents/Resources`, { recursive: true });
  await cp(binary, `${app}/Contents/MacOS/FullPedal`);
  await chmod(`${app}/Contents/MacOS/FullPedal`, 0o755);
  await cp("packaging/icons/FullPedal.icns", `${app}/Contents/Resources/FullPedal.icns`);
  await cp("LICENSE", `${app}/Contents/Resources/LICENSE`);
  if (notices) await cp(notices, `${app}/Contents/Resources/THIRD-PARTY-NOTICES.html`);
  await Bun.write(`${app}/Contents/Info.plist`, infoPlist(v));
  return app;
}

function infoPlist(version: string) {
  const entries: [string, string | boolean][] = [
    ["CFBundleName", "FullPedal"],
    ["CFBundleDisplayName", "FullPedal"],
    ["CFBundleIdentifier", "com.maikumori.fullpedal"],
    ["CFBundleExecutable", "FullPedal"],
    ["CFBundleIconFile", "FullPedal"],
    ["CFBundlePackageType", "APPL"],
    ["CFBundleShortVersionString", version.split("-")[0]],
    ["CFBundleVersion", version],
    ["LSApplicationCategoryType", "public.app-category.utilities"],
    ["LSMinimumSystemVersion", "13.0"],
    ["LSUIElement", true],
    ["NSHighResolutionCapable", true],
    ["NSHumanReadableCopyright", "Copyright © 2026 Miks Kalnins. GPL-3.0-or-later."],
  ];
  const body = entries
    .map(([key, value]) =>
      typeof value === "boolean"
        ? `    <key>${key}</key><${value}/>`
        : `    <key>${key}</key><string>${value}</string>`,
    )
    .join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
${body}
</dict>
</plist>
`;
}
