import { expect, test } from "bun:test";

import { checkAppNames, checkCoreDependencies, checkLayout, reachable } from "./gate";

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
      { id: "1", name: "link-core" },
      { id: "2", name: "iroh" },
      { id: "3", name: last },
    ],
    resolve: {
      nodes: [
        { id: "1", dependencies: ["2"] },
        { id: "2", dependencies: ["3"] },
      ],
    },
  });
  expect(checkCoreDependencies(reachable(metadata("tokio"), "link-core"))).toEqual([]);
  expect(checkCoreDependencies(reachable(metadata("nsh-core"), "link-core"))).toHaveLength(1);
  expect(checkCoreDependencies(reachable(metadata("xshell-ui"), "link-core"))).toHaveLength(1);
});

test("link's code names no app", () => {
  expect(checkAppNames(new Map([["src/lib.rs", 'const ALPN: &str = "xshell/link/ctl/1";']]))).toEqual([]);
  expect(checkAppNames(new Map([["src/lib.rs", "//\n// for DSH"]]))[0]?.where).toBe("src/lib.rs:2");
});
