// Shared by the scripts in this folder. Every `$` command runs from the repository root.
import { $ } from "bun";
import { resolve } from "node:path";

export const root = resolve(import.meta.dir, "..");
$.cwd(root);

/** The workspace version from Cargo.toml. */
export async function version(): Promise<string> {
  const cargo = Bun.TOML.parse(await Bun.file(`${root}/Cargo.toml`).text()) as {
    workspace: { package: { version: string } };
  };
  return cargo.workspace.package.version;
}

/** Fetches `url` to `path` unless it's already there, and checks its SHA-256. */
export async function fetchPinned(url: string, path: string, sha256: string): Promise<void> {
  const file = Bun.file(path);
  if (!(await file.exists())) {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${url}: ${response.status}`);
    await Bun.write(path, response);
  }
  const hash = new Bun.CryptoHasher("sha256").update(await file.arrayBuffer()).digest("hex");
  if (hash !== sha256) throw new Error(`${path}: expected sha256 ${sha256}, got ${hash}`);
}

/** The third-party notices: `FULLPEDAL_NOTICES` when CI made them already, otherwise fresh. */
export async function notices(dir: string): Promise<string> {
  const given = process.env.FULLPEDAL_NOTICES;
  if (given) return resolve(root, given);
  const path = `${dir}/THIRD-PARTY-NOTICES.html`;
  await $`cargo about generate --locked -o ${path} about.hbs`;
  return path;
}
