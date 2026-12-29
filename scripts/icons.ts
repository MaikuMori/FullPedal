// Renders the packaging icons from crates/fullpedal/assets/icon.svg. Needs rsvg-convert,
// iconutil (macOS) and ImageMagick. Run after changing the icon and commit the results.
import { $ } from "bun";
import { mkdir, mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import "./lib";

const svg = "crates/fullpedal/assets/icon.svg";
const out = "packaging/icons";
const tmp = await mkdtemp(join(tmpdir(), "fullpedal-icons-"));

try {
  const render = (size: number, path: string) =>
    $`rsvg-convert -w ${size} -h ${size} ${svg} -o ${path}`;

  const iconset = join(tmp, "FullPedal.iconset");
  await mkdir(iconset);
  for (const size of [16, 32, 128, 256, 512]) {
    await render(size, join(iconset, `icon_${size}x${size}.png`));
    await render(size * 2, join(iconset, `icon_${size}x${size}@2x.png`));
  }
  await $`iconutil -c icns ${iconset} -o ${out}/FullPedal.icns`;

  const ico = [16, 20, 24, 32, 40, 48, 64, 256].map((size) => join(tmp, `ico-${size}.png`));
  for (const path of ico) await render(Number(path.match(/ico-(\d+)/)![1]), path);
  await $`magick ${ico} ${out}/fullpedal.ico`;

  await render(256, `${out}/fullpedal-256.png`);
  await Bun.write(`${out}/fullpedal.svg`, Bun.file(svg));
  console.log(`Wrote ${out}`);
} finally {
  await rm(tmp, { recursive: true, force: true });
}
