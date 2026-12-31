// The rules of docs/ARCHITECTURE.md ("Checks") that no other tool judges. `make check` runs them.
// Run alone: `bun tools/gate.ts`.

import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

export type Finding = { check: string; where: string; message: string };

/** Folders at the root that hold no part of link, so Layout doesn't list them. Hidden ones are skipped too. */
const UNLISTED = new Set(["node_modules", "target"]);

/** Top-level folders that the first column of Layout's code block doesn't name. */
export function checkLayout(architecture: string, folders: string[]): Finding[] {
  const block = /## Layout\s+```\n([\s\S]*?)```/.exec(architecture)?.[1];
  if (block === undefined) {
    return [{ check: "layout", where: "docs/ARCHITECTURE.md", message: "has no Layout section with a code block" }];
  }
  const listed = new Set([...block.matchAll(/^([\w.-]+)\//gm)].map((match) => match[1]));
  return folders
    .filter((name) => !name.startsWith(".") && !UNLISTED.has(name) && !listed.has(name))
    .map((name) => ({ check: "layout", where: name, message: "is a top-level folder that Layout doesn't list" }));
}

/** NSH and ui.xshell crates among the names of the crates that `where`, a crate for servers too, reaches. */
export function checkHeadless(where: string, crates: string[]): Finding[] {
  return crates
    .filter((name) => /^(nsh([-_]|$)|xshell-ui$|xshell-link-nsh$)/.test(name))
    .map((name) => ({ check: "dependencies", where, message: `depends on ${name}` }));
}

/** Apps that embed link. Add one when it starts to. */
const APPS = /\bdsh\b|deepseek/i;

/** An app's name in link's own code. */
export function checkAppNames(files: Map<string, string>): Finding[] {
  return [...files].flatMap(([path, text]) =>
    text.split("\n").flatMap((line, index) => {
      const name = APPS.exec(line)?.[0];
      return name === undefined
        ? []
        : [{ check: "app names", where: `${path}:${index + 1}`, message: `names an app, "${name}"` }];
    }),
  );
}

/** What `deploy/` runs that isn't at the iroh minor version link is built with. */
export function checkDeployedIroh(iroh: string, compose: string): Finding[] {
  const minor = (version: string) => version.split(".").slice(0, 2).join(".");
  const images = [...compose.matchAll(/^\s*image: (n0computer\/[\w-]+):v([\d.]+)$/gm)];
  if (images.length === 0) {
    return [{ check: "iroh", where: "deploy/compose.yaml", message: "names no n0computer image with a version" }];
  }
  return images.flatMap(([, image, version = ""]) =>
    minor(version) === minor(iroh)
      ? []
      : [{ check: "iroh", where: "deploy/compose.yaml", message: `has ${image} ${version}, but link is on ${iroh}` }],
  );
}

/** Link's packages, the only ones that may be built on xshell-link-core. */
const PACKAGES = new Set(["xshell-link-nsh", "xshell-link-rust"]);

/** Crates that use xshell-link-core itself in place of one of link's packages. */
export function checkCoreUsers(crates: Pick<Crate, "name" | "dependencies">[]): Finding[] {
  return crates
    .filter(
      ({ name, dependencies }) => !PACKAGES.has(name) && dependencies.some((used) => used.name === "xshell-link-core"),
    )
    .map(({ name }) => ({ check: "dependencies", where: name, message: "uses xshell-link-core, which is link's own" }));
}

/** What would bring screens to an app with the nshm: an export written in TSX, or the package they are made of. */
export function checkNoScreens(nshm: { exports?: Record<string, string>; dependencies?: object }): Finding[] {
  const screens = Object.values(nshm.exports ?? {}).filter((file) => file.endsWith(".tsx"));
  const brought = [...screens, ...Object.keys(nshm.dependencies ?? {})];
  return brought.map((what) => ({
    check: "screens",
    where: "nsh.json",
    message: `has "${what}", but screens are the app's`,
  }));
}

type Crate = { id: string; name: string; version: string; dependencies: { name: string }[] };

type Metadata = {
  packages: Crate[];
  resolve: { nodes: { id: string; dependencies: string[] }[] };
};

/** The names of every crate `root` reaches, on any platform, for building and testing too. */
export function reachable(metadata: Metadata, root: string): string[] {
  const names = new Map(metadata.packages.map((crate) => [crate.id, crate.name]));
  const edges = new Map(metadata.resolve.nodes.map((node) => [node.id, node.dependencies]));
  const start = metadata.packages.find((crate) => crate.name === root);
  if (!start) throw new Error(`no crate named ${root} in this workspace`);
  const seen = new Set([start.id]);
  for (const id of seen) for (const next of edges.get(id) ?? []) seen.add(next);
  seen.delete(start.id);
  return [...seen].map((id) => names.get(id) ?? id);
}

function run(root: string): Finding[] {
  const folders = readdirSync(root, { withFileTypes: true }).filter((entry) => entry.isDirectory());
  const cargo = Bun.spawnSync(["cargo", "metadata", "--format-version", "1", "--locked"], {
    cwd: root,
    stderr: "inherit",
  });
  if (!cargo.success) throw new Error("cargo metadata failed");
  const metadata = JSON.parse(cargo.stdout.toString()) as Metadata;
  const iroh = metadata.packages.find((crate) => crate.name === "iroh");
  if (!iroh) throw new Error("link doesn't depend on iroh");
  const sources = new Bun.Glob("{src,crates,examples}/**/*.{rs,ts,tsx,toml,json}").scanSync({ cwd: root });
  const own = [...sources].filter((path) => !/(^|[\\/])(target|node_modules)[\\/]/.test(path));
  return [
    ...checkLayout(
      readFileSync(join(root, "docs/ARCHITECTURE.md"), "utf8"),
      folders.map((entry) => entry.name),
    ),
    ...["xshell-link-core", "xshell-link-rust"].flatMap((name) => checkHeadless(name, reachable(metadata, name))),
    ...checkCoreUsers(metadata.packages),
    ...checkDeployedIroh(iroh.version, readFileSync(join(root, "deploy/compose.yaml"), "utf8")),
    ...checkNoScreens(JSON.parse(readFileSync(join(root, "nsh.json"), "utf8")) as Parameters<typeof checkNoScreens>[0]),
    ...checkAppNames(new Map(own.map((path) => [path, readFileSync(join(root, path), "utf8")]))),
  ];
}

if (import.meta.main) {
  const findings = run(join(import.meta.dir, ".."));
  for (const { check, where, message } of findings) console.error(`${where}: ${message} [${check}]`);
  if (findings.length > 0) process.exit(1);
}
