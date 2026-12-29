// The app's state, and all it does with link beyond what link's own connection UI does: starting, and the sample's
// protocol.

import { platform, signal } from "nsh";
import { type JoinedHost, Link } from "xshell-link";

import { inWords } from "./failures";

/** The sample host's own protocol: text there, text back; or, after a first line `count`, a number a second. */
const SAMPLE = "xshell/sample/1";

/** Where the sample host leaves word of its short codes, when it is started with the same `--discovery`. */
const DISCOVERY = "https://dns.link.xshell.app";

const SYSTEMS: Record<string, string> = {
  android: "Android",
  ios: "iOS",
  linux: "Linux",
  macos: "macOS",
  windows: "Windows",
};

const joined = await Link.hosts();
const failure = signal("");
const picked = signal("");

/** The hosts this device has joined (tracked where it is read). */
export const hosts = () => joined();

/** Why this device can't start, or nothing (tracked where it is read). */
export const startFailure = () => failure();

/** The host the person picked, or else the first (tracked where it is read). */
export const current = () => joined().find((host) => host.id === picked()) ?? joined()[0];

/** Shows a host. */
export const pick = (host: JoinedHost) => picked.set(host.id);

/** Starts this device. */
export async function start() {
  try {
    await Link.start({
      name: `Sample client on ${SYSTEMS[platform.os] ?? platform.os}`,
      discovery: DISCOVERY,
    });
  } catch (error) {
    failure.set(inWords(error));
  }
}

/** Sends text to a host, and resolves with its answer or with why there is none. */
export async function send(host: JoinedHost, text: string): Promise<string> {
  try {
    const answer = await Link.request(host.id, SAMPLE, new TextEncoder().encode(text));
    return new TextDecoder().decode(answer);
  } catch (error) {
    return inWords(error);
  }
}

/** A count that is running. `stop` ends it; `ended` resolves then, or with why it broke off. */
export type Count = { stop: () => void; ended: Promise<string> };

/** Lets a host count, and calls `onNumber` with each number as it comes. */
export function count(host: JoinedHost, onNumber: (number: string) => void): Count {
  const opening = Link.open(host.id, SAMPLE);
  const run = async () => {
    try {
      const stream = await opening;
      await stream.send(new TextEncoder().encode("count\n"));
      const decoder = new TextDecoder();
      let rest = "";
      for (;;) {
        // eslint-disable-next-line no-await-in-loop -- the next bytes come after these
        const bytes = await stream.read();
        if (bytes === null) return "";
        // A line can come in pieces, and several at once.
        const lines = (rest + decoder.decode(bytes, { stream: true })).split("\n");
        rest = lines.pop() ?? "";
        lines.forEach(onNumber);
      }
    } catch (error) {
      return inWords(error);
    }
  };
  // The host sees the end of this side, and ends its own.
  const stop = () => void opening.then((stream) => stream.finish()).catch(() => {});
  return { stop, ended: run() };
}
