// The sample client's screen, with link's functions played by the test: what the person sees and is asked. The whole way,
// with a host at the other end, is tested in tests/sample_client.rs, and so are failures: a stand-in's error has no code.

import { Camera, type Frame as Picture, memoryBackend, type MemoryCamera } from "nsh-camera";
import { type Frame, generate } from "nsh-qr-code";
import { expect, open, test } from "nsh/test";
import type { OpenOptions } from "nsh/test";

import { asBitmap, NoCamera, scan } from "./src/scanning";

/** A real code, of a host that is long gone. */
const CODE = "link1aaaqeayeaudaocajbifqydiob4adw2rhxthlnjbnmkr2rubkn4gxgzjscv3r3ysduy5masfbrnm5ukia";

const JOINED = {
  id: "3b6a27bcceb6a42d62a3a8d02a6f0d73653215771de243a63ac048a18b59da29",
  name: "Home computer",
  joined: 0,
  presence: { state: "connecting" },
};

type Stand = {
  startHost?: (options: unknown) => unknown;
  pair?: (code: string) => unknown;
  start?: () => unknown;
};

/** Opens the app, running, and keeps the codes it pairs with. */
async function sample(stand: Stand = {}, options: OpenOptions = {}) {
  const paired: string[] = [];
  const app = await open("./App.tsx", {
    ...options,
    modules: {
      "xshell-link-nsh/native": {
        "Link.start": stand.start ?? (() => null),
        "LinkHost.start": stand.startHost ?? (() => null),
        "Link.pair": (code: string) => {
          paired.push(code);
          return stand.pair?.(code) ?? JOINED;
        },
      },
    },
  });
  return { app, paired };
}

test("a pasted code pairs at once, and leaves the field empty", async () => {
  const { app, paired } = await sample();
  await app.press("role:button[Paste the pairing code]");
  await app.type("label:Pairing code", ` ${CODE} `);
  await app.press("role:button[Pair]");
  // The page of the computer comes up.
  await app.waitFor("id:host");
  expect(paired).toEqual([CODE]);
  await app.back();
  expect(app.shows("label:Pairing code")).toBe(false);
  await app.press("role:button[Paste the pairing code]");
  expect(app.value("label:Pairing code")).toBe("");
});

test("a code that didn't work stays, says why, and can be tried again", async () => {
  let working = false;
  const { app, paired } = await sample({
    pair: () => {
      if (!working) throw new Error("The first went wrong");
      return JOINED;
    },
  });
  await app.press("role:button[Paste the pairing code]");
  await app.type("label:Pairing code", CODE);
  await app.press("role:button[Pair]");
  await app.waitFor("The first went wrong");
  expect(app.value("label:Pairing code")).toBe(CODE);
  working = true;
  await app.press("role:button[Pair]");
  await app.waitFor("id:host");
  expect(paired).toEqual([CODE, CODE]);
});

const RESOLUTION = { width: 1920, height: 1080 };

/** What a camera sees: a code, eight pixels a module, on a white wall. Without a text, only the wall. */
async function pictureOf(text?: string): Promise<Picture> {
  const data = new Uint8Array(RESOLUTION.width * RESOLUTION.height * 4).fill(255);
  if (text !== undefined) {
    const { size, modules } = await generate(text, { ecLevel: "medium" });
    for (let y = 0; y < size * 8; y++) {
      for (let x = 0; x < size * 8; x++) {
        if (!modules[Math.floor(y / 8) * size + Math.floor(x / 8)]) continue;
        const at = ((y + 100) * RESOLUTION.width + x + 100) * 4;
        data.fill(0, at, at + 3);
      }
    }
  }
  return { data, resolution: RESOLUTION, orientation: "portrait-up" };
}

function cameraThatSees(pictures: Picture[]) {
  const backend = memoryBackend({ devices: [{ id: "back", name: "Back", position: "back" }] });
  backend.queueFrames(pictures);
  return backend;
}

test("a scan shows what the camera sees until it has read a code, and lets go of the camera", async () => {
  const backend = cameraThatSees([await pictureOf(), await pictureOf(CODE), await pictureOf()]);
  const seen: number[] = [];
  const onPicture = ({ width, height }: Frame) => void seen.push(width, height);
  expect(await scan(onPicture, new AbortController().signal, new Camera({ backend }))).toBe(CODE);
  expect(seen).toEqual([960, 540, 960, 540]);
  expect(backend.closes()).toBe(1);
});

test("a scan that is stopped ends without a code, and lets go of the camera", async () => {
  const backend = cameraThatSees([await pictureOf(CODE)]);
  const stopping = new AbortController();
  expect(await scan(() => stopping.abort(), stopping.signal, new Camera({ backend }))).toBe(null);
  expect(backend.closes()).toBe(1);
});

test("a scan says why there can be none", async () => {
  const reasonWith = (backend: MemoryCamera) =>
    scan(() => {}, new AbortController().signal, new Camera({ backend })).catch((error: unknown) =>
      error instanceof NoCamera ? error.reason : error,
    );
  expect(await reasonWith(memoryBackend())).toBe("none");
  expect(await reasonWith(memoryBackend({ permission: "denied" }))).toBe("denied");
});

test("a picture becomes a file with its rows from the bottom up", async () => {
  const file = await asBitmap({ width: 2, height: 2, luma: new Uint8Array([1, 2, 3, 4]) }).bytes();
  expect(new TextDecoder().decode(file.subarray(0, 2))).toBe("BM");
  expect([...file.subarray(54 + 1024)]).toEqual([3, 4, 0, 0, 1, 2, 0, 0]);
});

test("it speaks the person's language", async () => {
  const { app } = await sample({}, { locale: "zh-CN" });
  expect(app.shows("role:button[扫描配对码]")).toBe(true);
  expect(app.shows("连接你的电脑")).toBe(true);
  const traditional = await sample({}, { locale: "zh-TW" });
  expect(traditional.app.shows("連接你的電腦")).toBe(true);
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
  await app.press("label:Let devices connect to this computer");
  await app.waitFor("Another host is running here");
  expect(app.shows("role:button[Show a pairing code]")).toBe(false);
  const phone = await sample({}, { platform: "ios" });
  expect(phone.app.shows("This computer")).toBe(false);
});

test("the relay for this computer has to be an address, and is there the next time", async () => {
  const started: unknown[] = [];
  const { app } = await sample(
    { startHost: (options) => void started.push(options) },
    { platform: "macos", storage: { relay: "relay.example.com" } },
  );
  expect(app.shows("id:relay-trigger >> text:relay.example.com")).toBe(true);
  await app.press("label:Let devices connect to this computer");
  await app.waitFor("The relay must be a web address, such as https://relay.example.com");
  // Where to put it right.
  expect(app.value("label:Address of the relay")).toBe("relay.example.com");
  expect(started).toEqual([]);
});

test("an app that can't start says so and offers nothing", async () => {
  const { app } = await sample({
    start: () => {
      throw new Error("Another host or client is running on this state folder");
    },
  });
  await app.waitFor("Another host or client is running on this state folder");
  expect(app.shows("role:button[Scan the pairing code]")).toBe(false);
  expect(app.shows("role:button[Paste the pairing code]")).toBe(false);
});
