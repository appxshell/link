// The app's state, and what it does with link besides pairing: starting, and what it asks of a host.

import { signal } from "nsh";
import { type JoinedHost, Link } from "xshell-link-nsh";

import { DEVICE_NAME } from "./device";
import { inWords } from "./failures";

const joined = await Link.hosts();
const begun = signal(false);
const failure = signal("");

/** The hosts this device has joined (tracked where it is read). */
export const hosts = () => joined();

/** Why this device can't start, or nothing (tracked where it is read). */
export const startFailure = () => failure();

/** Whether `hosts` and `startFailure` say how it is, and not only that nothing is known yet (tracked where it is read). */
export const started = () => begun();

/** Starts this device. */
export async function start() {
  try {
    await Link.start({ name: DEVICE_NAME });
  } catch (error) {
    failure.set(inWords(error));
  }
  begun.set(true);
}

/** Sends text to a host, and resolves with its answer or with why there is none. */
export async function send(host: JoinedHost, text: string): Promise<string> {
  try {
    const answer = await Link.fetch(host.id, "/messages", { method: "POST", body: text });
    return await answer.text();
  } catch (error) {
    return inWords(error);
  }
}

/** A count that is running. `stop` ends it; `ended` resolves then, or with why it broke off. */
export type Count = { stop: () => void; ended: Promise<string> };

/** Lets a host count, and calls `onNumber` with each number as it comes. */
export function count(host: JoinedHost, onNumber: (number: string) => void): Count {
  const stopping = new AbortController();
  const run = async () => {
    try {
      const { body } = await Link.fetch(host.id, "/count", { signal: stopping.signal });
      const decoder = new TextDecoder();
      let rest = "";
      for await (const bytes of body ?? []) {
        // A line can come in pieces, and several at once.
        const lines = (rest + decoder.decode(bytes, { stream: true })).split("\n");
        rest = lines.pop() ?? "";
        lines.forEach(onNumber);
      }
      return "";
    } catch (error) {
      return stopping.signal.aborted ? "" : inWords(error);
    }
  };
  return { stop: () => stopping.abort(), ended: run() };
}
