import { expect, test } from "bun:test";

import {
  checkAppNames,
  checkCoreUsers,
  checkDeployedIroh,
  checkHeadless,
  checkLayout,
  checkNoScreens,
  reachable,
} from "./gate";

const ARCHITECTURE = "## Layout\n\n```\nsrc/        the nshm\n  link/     Link\ndocs/       this\n```\n";

test("a top-level folder has to be in Layout", () => {
  expect(checkLayout(ARCHITECTURE, ["src", "docs", ".git", "target"])).toEqual([]);
  expect(checkLayout(ARCHITECTURE, ["utils"])[0]?.where).toBe("utils");
  // A folder inside another one isn't a top-level folder.
  expect(checkLayout(ARCHITECTURE, ["link"])).toHaveLength(1);
});

test("link-core reaches no NSH or ui.xshell crate, however deep", () => {
  const metadata = (last: string) => ({
    packages: [
      { id: "1", name: "link-core", version: "0.1.0", dependencies: [] },
      { id: "2", name: "iroh", version: "1.7.0", dependencies: [] },
      { id: "3", name: last, version: "1.0.0", dependencies: [] },
    ],
    resolve: {
      nodes: [
        { id: "1", dependencies: ["2"] },
        { id: "2", dependencies: ["3"] },
      ],
    },
  });
  expect(checkHeadless("link-core", reachable(metadata("tokio"), "link-core"))).toEqual([]);
  expect(checkHeadless("link-core", reachable(metadata("nsh-core"), "link-core"))).toHaveLength(1);
  expect(checkHeadless("link-core", reachable(metadata("xshell-ui"), "link-core"))).toHaveLength(1);
});

test("what deploy/ runs is at link's iroh minor version", () => {
  const compose = (relay: string) =>
    `  relay:\n    image: n0computer/iroh-relay:v${relay}\n  discovery:\n    image: n0computer/iroh-dns-server:v1.7.0\n`;
  expect(checkDeployedIroh("1.7.2", compose("1.7.0"))).toEqual([]);
  expect(checkDeployedIroh("1.7.2", compose("1.6.4"))).toHaveLength(1);
  expect(checkDeployedIroh("1.8.0", compose("1.7.0"))).toHaveLength(2);
  expect(checkDeployedIroh("1.7.0", "services:\n")).toHaveLength(1);
});

test("only link's packages are built on link-core", () => {
  const crate = (name: string) => ({ name, dependencies: [{ name: "link-core" }] });
  expect(checkCoreUsers([crate("xshell-link"), crate("xshell-link-sdk")])).toEqual([]);
  expect(checkCoreUsers([crate("sample-host")])[0]?.where).toBe("sample-host");
});

test("the nshm brings no screens", () => {
  expect(checkNoScreens({ exports: { "xshell-link": "src/index.ts" } })).toEqual([]);
  const screens = { exports: { "xshell-link/ui": "ui/index.tsx" }, dependencies: { "xshell-ui": {} } };
  expect(checkNoScreens(screens)).toHaveLength(2);
});

test("link's code names no app", () => {
  expect(checkAppNames(new Map([["src/lib.rs", 'const ALPN: &str = "xshell/link/ctl/1";']]))).toEqual([]);
  expect(checkAppNames(new Map([["src/lib.rs", "//\n// for DSH"]]))[0]?.where).toBe("src/lib.rs:2");
});
