// The sample client's screen, with link's functions played by the test: what the person sees and is asked. The whole way,
// with a host at the other end, is tested in tests/sample_client.rs.

import { expect, open, test } from "nsh/test";
import type { App } from "nsh/test";

/** A real link, of a host that is long gone. */
const LINK =
  "https://link.xshell.app/pair#link1aaaqeayeaudaocajbifqydiob4adw2rhxthlnjbnmkr2rubkn4gxgzjscv3r3ysduy5masfbrnm5ukia";

const JOINED = {
  id: "3b6a27bcceb6a42d62a3a8d02a6f0d73653215771de243a63ac048a18b59da29",
  name: "Home computer",
  joined: 0,
  presence: { state: "connecting" },
};

type Stand = { pair?: (link: string) => unknown; start?: () => unknown };

/** Opens the app, running, and keeps the links it pairs with. */
async function sample(stand: Stand = {}, url?: string) {
  const paired: string[] = [];
  const app = await open("./App.tsx", {
    ...(url === undefined ? {} : { urlScheme: url }),
    modules: {
      "xshell-link": {
        "Link.start": stand.start ?? (() => null),
        "Link.pair": (link: string) => {
          paired.push(link);
          return stand.pair?.(link) ?? JOINED;
        },
      },
    },
  });
  return { app, paired };
}

function answer(app: App, label: string) {
  app.onDialog(() => label);
}

async function paste(app: App, link: string) {
  await app.type("text:Pairing link", link);
  await app.press("role:button[Join]");
}

test("a pasted link asks before it joins", async () => {
  const { app, paired } = await sample();
  answer(app, "Join");
  await paste(app, LINK);
  await app.waitFor("Joined Home computer.");
  expect(app.dialogs()[0]?.title).toBe("Join this computer?");
  expect(paired).toEqual([LINK]);
});

test("a link that opened the app asks, and nothing is joined when the person declines", async () => {
  const { app, paired } = await sample({}, LINK);
  // Not answered by the test, a dialog's cancel button is pressed.
  expect(app.dialogs().length).toBe(1);
  expect(app.dialogs()[0]?.title).toBe("Join this computer?");
  answer(app, "Not now");
  await app.openWithUrl(LINK);
  expect(paired).toEqual([]);
  expect(app.shows("None yet")).toBe(true);
});

test("a link on another page doesn't reach the app", async () => {
  const { app } = await sample();
  await app.openWithUrl(LINK.replace("/pair", "/other"));
  expect(app.dialogs()).toEqual([]);
});

test("text that is no pairing link is refused without a question", async () => {
  const { app, paired } = await sample();
  await paste(app, "https://link.xshell.app/pair");
  await app.waitFor("This is not a pairing link, or it comes from a newer version.");
  expect(app.dialogs()).toEqual([]);
  expect(paired).toEqual([]);
});

test("a second link waits until the first is done with", async () => {
  let finish: () => void = () => {};
  const { app, paired } = await sample({
    pair: async () => {
      await new Promise<void>((resolve) => {
        finish = resolve;
      });
      return JOINED;
    },
  });
  answer(app, "Join");
  await app.openWithUrl(LINK);
  await app.waitFor("Joining…");
  await app.openWithUrl(LINK);
  expect(app.dialogs().length).toBe(1);
  finish();
  await app.waitFor("Joined Home computer.");
  // Lets the next question come, which the step answers.
  await app.wait(100);
  await app.waitFor("Joining…");
  expect(app.dialogs().length).toBe(2);
  expect(paired).toEqual([LINK, LINK]);
});

test("an app that can't start says so and offers nothing", async () => {
  const { app } = await sample({
    start: () => {
      throw new Error("Another host or client is running on this state folder");
    },
  });
  expect(app.shows("Another host or client is running on this state folder")).toBe(true);
  await app.type("text:Pairing link", LINK);
  expect(app.enabled("role:button[Join]")).toBe(false);
});
