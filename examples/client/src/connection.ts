// The app's state: this device as a client, and what the person was last told about joining a host.

import { platform, signal, UrlScheme } from "nsh";
import { AlertDialog } from "nsh/base";
import { type JoinedHost, Link } from "xshell-link";

import { inWords } from "./failures";

/** The sample host's own protocol: text there, text back. */
const SAMPLE = "xshell/sample/1";

const SYSTEMS: Record<string, string> = {
  android: "Android",
  ios: "iOS",
  linux: "Linux",
  macos: "macOS",
  windows: "Windows",
};

const joined = await Link.hosts();
const running = signal(false);
const joining = signal(false);
const news = signal("");

/** The hosts this device has joined (tracked where it is read). */
export const hosts = () => joined();

/** Whether this device can pair and send (tracked where it is read). */
export const isRunning = () => running();

/** Whether a host is being joined now (tracked where it is read). */
export const isJoining = () => joining();

/** The last thing to tell the person, or nothing (tracked where it is read). */
export const latestNews = () => news();

/** Starts this device, then listens for pairing links that open the app: the one that launched it included. */
export async function start() {
  try {
    await Link.start({ name: `Sample client on ${SYSTEMS[platform.os] ?? platform.os}` });
  } catch (error) {
    news.set(inWords(error));
    return;
  }
  running.set(true);
  UrlScheme.on("open", ({ url }) => void join(url));
}

// One question at a time: a link that comes while the person is being asked waits, and never takes the question's place.
let last: Promise<void> = Promise.resolve();

/** Joins the host a pairing link leads to, once the person has agreed. */
export function join(link: string): Promise<void> {
  last = last.then(async () => {
    try {
      await askAndPair(link);
    } catch (error) {
      news.set(inWords(error));
    } finally {
      joining.set(false);
    }
  });
  return last;
}

async function askAndPair(link: string): Promise<void> {
  const id = Link.hostOf(link);
  const known = joined().find((host) => host.id === id);
  const { action } = await AlertDialog.show({
    title: known ? `Join ${known.name} again?` : "Join this computer?",
    description: "A link leads to whoever made it. Join only if you made it yourself, or trust the person who did.",
    actions: [
      { id: "cancel", label: "Not now", role: "cancel" },
      { id: "join", label: "Join" },
    ],
  });
  if (action !== "join") return;
  news.set("");
  joining.set(true);
  const host = await Link.pair(link);
  news.set(`Joined ${host.name}.`);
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

/** Forgets a host, once the person has agreed. */
export async function forget(host: JoinedHost): Promise<void> {
  const { action } = await AlertDialog.show({
    title: `Forget ${host.name}?`,
    description: "To join it again you need a new link.",
    actions: [
      { id: "cancel", label: "Cancel", role: "cancel" },
      { id: "forget", label: "Forget", role: "destructive" },
    ],
  });
  if (action !== "forget") return;
  try {
    await Link.forget(host.id);
    news.set(`Forgot ${host.name}.`);
  } catch (error) {
    news.set(inWords(error));
  }
}
