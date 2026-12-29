// Builds FullPedal and packs it for release: an AppImage the updater replaces, a .deb with
// the udev rules, and a tarball. Runs on Debian or Ubuntu with dpkg-dev and file installed.
import { $ } from "bun";
import { chmod, cp, mkdir, rm, symlink } from "node:fs/promises";
import { arch as nodeArch } from "node:os";
import { dirname, resolve } from "node:path";
import { fetchPinned, notices, root, version } from "./lib";

/** appimagetool 1.9.1 and the type2 runtime from its 20251108 release. */
const TOOLS = {
  x86_64: {
    deb: "amd64",
    appimagetool: "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0",
    runtime: "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d",
  },
  aarch64: {
    deb: "arm64",
    appimagetool: "f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158",
    runtime: "00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444",
  },
};

// Packages get 0755 folders and 0644 files whatever the builder's umask.
process.umask(0o022);

const out = resolve(root, process.argv[2] ?? "dist");
const v = await version();
const arch = nodeArch() === "arm64" ? "aarch64" : "x86_64";
const tools = TOOLS[arch];
const stage = `${root}/target/package-linux`;
await rm(stage, { recursive: true, force: true });
await mkdir(stage, { recursive: true });
await mkdir(out, { recursive: true });

await $`cargo build --release --locked -p fullpedal`;
const bin = `${root}/target/release/fullpedal`;
const rules = `${stage}/70-fullpedal.rules`;
await Bun.write(rules, await $`${bin} --udev-rules`.text());
const notice = await notices(stage);

/** Copies `from` to `to`, making folders, with `mode`. */
async function put(from: string, to: string, mode = 0o644) {
  await mkdir(dirname(to), { recursive: true });
  await cp(from, to);
  await chmod(to, mode);
}

// AppImage
const cache = `${root}/target/appimage-tools`;
await mkdir(cache, { recursive: true });
const appimagetool = `${cache}/appimagetool-${arch}.AppImage`;
const runtime = `${cache}/runtime-${arch}`;
await fetchPinned(
  `https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-${arch}.AppImage`,
  appimagetool,
  tools.appimagetool,
);
await fetchPinned(
  `https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-${arch}`,
  runtime,
  tools.runtime,
);
await chmod(appimagetool, 0o755);

const appdir = `${stage}/FullPedal.AppDir`;
await put(bin, `${appdir}/usr/bin/fullpedal`, 0o755);
await put("packaging/linux/fullpedal.desktop", `${appdir}/fullpedal.desktop`);
await put("packaging/icons/fullpedal.svg", `${appdir}/fullpedal.svg`);
await put("packaging/icons/fullpedal.svg", `${appdir}/usr/share/icons/hicolor/scalable/apps/fullpedal.svg`);
await put("LICENSE", `${appdir}/usr/share/doc/fullpedal/LICENSE`);
await put(notice, `${appdir}/usr/share/doc/fullpedal/THIRD-PARTY-NOTICES.html`);
await symlink("usr/bin/fullpedal", `${appdir}/AppRun`);
const appimage = `${out}/FullPedal-${v}-linux-${arch}.AppImage`;
await $`${appimagetool} --no-appstream --runtime-file ${runtime} ${appdir} ${appimage}`.env({
  ...process.env,
  APPIMAGE_EXTRACT_AND_RUN: "1",
  ARCH: arch,
});

// .deb
const deb = `${stage}/deb`;
await put(bin, `${deb}/usr/bin/fullpedal`, 0o755);
await put("packaging/linux/fullpedal.desktop", `${deb}/usr/share/applications/fullpedal.desktop`);
await put("packaging/icons/fullpedal.svg", `${deb}/usr/share/icons/hicolor/scalable/apps/fullpedal.svg`);
await put(rules, `${deb}/usr/lib/udev/rules.d/70-fullpedal.rules`);
await Bun.write(`${deb}/usr/lib/modules-load.d/fullpedal.conf`, "uinput\n");
await put("LICENSE", `${deb}/usr/share/doc/fullpedal/copyright`);
await put(notice, `${deb}/usr/share/doc/fullpedal/THIRD-PARTY-NOTICES.html`);
await put("packaging/linux/postinst", `${deb}/DEBIAN/postinst`, 0o755);
const pedals = [...new Set((await Bun.file(rules).text()).match(/(?<=KERNELS==")[^"]+/g) ?? [])];
const postrm = await Bun.file("packaging/linux/postrm").text();
await Bun.write(`${deb}/DEBIAN/postrm`, postrm.replace("@PEDALS@", pedals.join(" | ")));
await chmod(`${deb}/DEBIAN/postrm`, 0o755);
await Bun.write(`${stage}/debian/control`, "Source: fullpedal\n");
const shlibs = await $`dpkg-shlibdeps -O deb/usr/bin/fullpedal`.cwd(stage).quiet().text();
// gpui loads the graphics and Wayland libraries at run time, so dpkg-shlibdeps can't see them.
const depends = [
  shlibs.match(/^shlibs:Depends=(.*)$/m)?.[1],
  "libvulkan1, libegl1, libwayland-client0",
]
  .filter(Boolean)
  .join(", ");
const size = (await $`du -sk ${deb}`.text()).split("\t")[0];
await Bun.write(
  `${deb}/DEBIAN/control`,
  `Package: fullpedal
Version: ${v}
Architecture: ${tools.deb}
Maintainer: Miks Kalnins <MiksKalnins@maikumori.com>
Installed-Size: ${size}
Depends: ${depends}
Recommends: mesa-vulkan-drivers | vulkan-icd
Suggests: gnome-shell-extension-appindicator
Section: utils
Priority: optional
Homepage: https://github.com/MaikuMori/FullPedal
Description: Foot pedal actions per app
 Maps USB foot pedal presses to keys, text, shortcuts, scrolling and apps,
 with a profile for each app. Works from the system tray.
`,
);
await $`dpkg-deb --root-owner-group --build ${deb} ${out}/fullpedal_${v}_${tools.deb}.deb`;

// Tarball
const name = `FullPedal-${v}-linux-${arch}`;
const tarball = `${stage}/${name}`;
await put(bin, `${tarball}/fullpedal`, 0o755);
await put("packaging/linux/fullpedal.desktop", `${tarball}/fullpedal.desktop`);
await put("packaging/icons/fullpedal.svg", `${tarball}/fullpedal.svg`);
await put(rules, `${tarball}/70-fullpedal.rules`);
await put("LICENSE", `${tarball}/LICENSE`);
await put(notice, `${tarball}/THIRD-PARTY-NOTICES.html`);
await $`tar -C ${stage} -czf ${out}/${name}.tar.gz ${name}`;

console.log(`Wrote ${out}`);
