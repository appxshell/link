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

/** NSH and ui.xshell crates among the names of the crates link-core reaches. */
export function checkCoreDependencies(crates: string[]): Finding[] {
  return crates
    .filter((name) => /^(nsh|xshell)([-_]|$)/.test(name))
    .map((name) => ({ check: "dependencies", where: "link-core", message: `depends on ${name}` }));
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

type Metadata = {
  packages: { id: string; name: string }[];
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
  const sources = new Bun.Glob("{src,ui,crates,examples}/**/*.{rs,ts,tsx,toml,json}").scanSync({ cwd: root });
  const own = [...sources].filter((path) => !/(^|[\\/])(target|node_modules)[\\/]/.test(path));
  return [
    ...checkLayout(
      readFileSync(join(root, "docs/ARCHITECTURE.md"), "utf8"),
      folders.map((entry) => entry.name),
    ),
    ...checkCoreDependencies(reachable(metadata, "link-core")),
    ...checkAppNames(new Map(own.map((path) => [path, readFileSync(join(root, path), "utf8")]))),
  ];
}

if (import.meta.main) {
  const findings = run(join(import.meta.dir, ".."));
  for (const { check, where, message } of findings) console.error(`${where}: ${message} [${check}]`);
  if (findings.length > 0) process.exit(1);
}
