// The sample client's screen, with link's functions played by the test: what the person sees and is asked. The whole way,
// with a host at the other end, is tested in tests/sample_client.rs, and so are failures: a stand-in's error has no code.

import { expect, open, test } from "nsh/test";
import type { App, OpenOptions } from "nsh/test";

/** A real link, of a host that is long gone. */
const LINK =
  "https://link.xshell.app/pair#link1aaaqeayeaudaocajbifqydiob4adw2rhxthlnjbnmkr2rubkn4gxgzjscv3r3ysduy5masfbrnm5ukia";

const JOINED = {
  id: "3b6a27bcceb6a42d62a3a8d02a6f0d73653215771de243a63ac048a18b59da29",
  name: "Home computer",
  joined: 0,
  presence: { state: "connecting" },
};

type Stand = {
  startHost?: (options: unknown) => unknown;
  pair?: (link: string) => unknown;
  start?: () => unknown;
  find?: (code: string) => unknown;
};

/** Opens the app, running, and keeps the links it pairs with. */
async function sample(stand: Stand = {}, options: OpenOptions = {}) {
  const paired: string[] = [];
  const app = await open("./App.tsx", {
    ...options,
    modules: {
      "xshell-link/native": {
        "Link.start": stand.start ?? (() => null),
        "LinkHost.start": stand.startHost ?? (() => null),
        "Link.pair": (link: string) => {
          paired.push(link);
          return stand.pair?.(link) ?? JOINED;
        },
        "Link.find": (code: string) => stand.find?.(code),
      },
    },
  });
  return { app, paired };
}

const QUESTION = "id:join-question";

async function paste(app: App, link: string) {
  await app.type("label:Pairing link or code", link);
  await app.press("role:button[Join]");
}

test("a pasted link asks before it joins", async () => {
  const { app, paired } = await sample();
  await paste(app, LINK);
  await app.waitFor(`${QUESTION} >> text:Join this computer?`);
  expect(paired).toEqual([]);
  await app.press(`${QUESTION} >> role:button[Join]`);
  await app.waitFor(QUESTION, { state: "gone" });
  expect(paired).toEqual([LINK]);
  expect(app.value("label:Pairing link or code")).toBe("");
});

// Up to the question: a stand-in gives values alone, not a found host's methods.
test("a typed code finds the computer, and the question has its name", async () => {
  const typed: string[] = [];
  const { app, paired } = await sample({
    find: (code) => {
      typed.push(code);
      return { name: "Home computer" };
    },
  });
  await paste(app, " 0123 4567-8901 ");
  await app.waitFor(`${QUESTION} >> text:Join Home computer?`);
  expect(typed).toEqual(["0123 4567-8901"]);
  expect(paired).toEqual([]);
});

test("a link that opened the app asks, and nothing is joined when the person declines", async () => {
  const { app, paired } = await sample({}, { urlScheme: LINK });
  await app.waitFor(QUESTION);
  await app.press("role:button[Not now]");
  await app.waitFor(QUESTION, { state: "gone" });
  expect(paired).toEqual([]);
  expect(app.shows("No computers joined yet")).toBe(true);
});

test("the return key declines, so a key meant for something else joins nothing", async () => {
  const { app, paired } = await sample({}, { platform: "macos" });
  await app.openWithUrl(LINK);
  await app.waitFor(QUESTION);
  await app.keyboard.press("enter");
  await app.waitFor(QUESTION, { state: "gone" });
  expect(paired).toEqual([]);
});

test("a link on another page doesn't reach the app", async () => {
  const { app } = await sample();
  await app.openWithUrl(LINK.replace("/pair", "/other"));
  expect(app.shows(QUESTION)).toBe(false);
});

test("text that is no pairing link is refused without a question", async () => {
  const { app, paired } = await sample();
  await paste(app, "https://link.xshell.app/pair");
  await app.waitFor("This is not a pairing link, or it comes from a newer version");
  expect(app.shows(QUESTION)).toBe(false);
  expect(paired).toEqual([]);
});

test("a second link waits until the first is done with, and a link opened twice asks once", async () => {
  let finish: () => void = () => {};
  const { app, paired } = await sample({
    pair: () =>
      new Promise((resolve) => {
        finish = () => resolve(JOINED);
      }),
  });
  // The ticket alone is a link too.
  const [, ticket = ""] = LINK.split("#");
  await paste(app, ticket);
  await app.press(`${QUESTION} >> role:button[Join]`);
  await app.openWithUrl(LINK);
  await app.openWithUrl(LINK);
  expect(paired).toEqual([ticket]);
  expect(app.enabled(`${QUESTION} >> role:button[Not now]`)).toBe(false);
  finish();
  await app.waitUntil(() => app.enabled(`${QUESTION} >> role:button[Not now]`));
  await app.press(`${QUESTION} >> role:button[Join]`);
  finish();
  await app.waitFor(QUESTION, { state: "gone" });
  expect(paired).toEqual([ticket, LINK]);
});

test("what went wrong with one link isn't shown with the next", async () => {
  const { app } = await sample({
    pair: () => {
      throw new Error("The first went wrong");
    },
  });
  // Both open the app, so the same dialog asks twice.
  await app.openWithUrl(LINK);
  await app.press(`${QUESTION} >> role:button[Join]`);
  await app.waitFor("The first went wrong");
  await app.openWithUrl(LINK.replace("#", "?again#"));
  await app.press(`${QUESTION} >> role:button[Close]`);
  await app.waitFor(`${QUESTION} >> role:button[Not now]`);
  expect(app.shows("The first went wrong")).toBe(false);
  expect(app.enabled(`${QUESTION} >> role:button[Join]`)).toBe(true);
});

test("it speaks the person's language", async () => {
  const { app } = await sample({}, { locale: "zh-CN" });
  await app.type("label:配对链接或短码", LINK);
  await app.press("role:button[加入]");
  await app.waitFor("加入这台电脑？");
  await app.press("role:button[暂不加入]");
  expect(app.shows("已加入的电脑")).toBe(true);
  const traditional = await sample({}, { locale: "zh-TW" });
  expect(traditional.app.shows("還沒有加入任何電腦")).toBe(true);
});

test("a computer that can't be a host says why, and a phone doesn't offer it", async () => {
  const { app } = await sample(
    {
      startHost: () => {
        throw new Error("Another host is running here");
      },
    },
    { platform: "macos" },
  );
  await app.press("label:Let devices join this computer");
  await app.waitFor("Another host is running here");
  expect(app.shows("role:button[Invite a device]")).toBe(false);
  const phone = await sample({}, { platform: "ios" });
  expect(phone.app.shows("This computer")).toBe(false);
});

test("the relay for this computer has to be an address, and is there the next time", async () => {
  const started: unknown[] = [];
  const { app } = await sample(
    { startHost: (options) => void started.push(options) },
    { platform: "macos", storage: { relay: "relay.example.com" } },
  );
  expect(app.value("label:Relay")).toBe("relay.example.com");
  await app.press("label:Let devices join this computer");
  await app.waitFor("The relay must be a web address, such as https://relay.example.com");
  expect(started).toEqual([]);
});

test("an app that can't start says so and offers nothing", async () => {
  const { app } = await sample({
    start: () => {
      throw new Error("Another host or client is running on this state folder");
    },
  });
  await app.waitFor("Another host or client is running on this state folder");
  expect(app.shows("role:button[Join]")).toBe(false);
});
