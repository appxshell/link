// This computer as a host: letting devices join it, and answering what the sample asks of a host.

import { signal, Storage } from "nsh";
import { type LinkHandler, LinkHost } from "xshell-link";

import { DEVICE_NAME } from "./deviceName";

const paired = await LinkHost.devices();
const running = signal(false);
const relayed = signal((await Storage.getItem("relay")) ?? "");

/** The devices that have joined this computer, empty while it isn't a host (tracked where it is read). */
export const devices = () => paired();

/** Whether devices can reach this computer now (tracked where it is read). */
export const hosting = () => running();

/** The address of the relay the person chose, or nothing (tracked where it is read). */
export const relay = () => relayed();

/** Whether `address` can be a relay's. */
export const isRelay = (address: string) => /^https?:\/\//.test(address) && URL.canParse(address);

/**
 * Lets devices reach this computer: those on the same network, and with a relay those elsewhere too. Keeps the relay
 * for the next time.
 */
export async function startHosting(address: string) {
  await LinkHost.start({
    name: DEVICE_NAME,
    pairingPage: "https://link.xshell.app/pair",
    relays: address === "" ? [] : [address],
  });
  relayed.set(address);
  await Storage.setItem("relay", address);
  await LinkHost.serve(answer);
  running.set(true);
}

/** Lets go of them. They stay joined, for the next time. */
export async function stopHosting() {
  await LinkHost.stop();
  running.set(false);
}

/** What the sample host answers too: a message with this computer's name after it, and a count. */
const answer: LinkHandler = async (request) => {
  const { pathname } = new URL(request.url);
  if (request.method === "POST" && pathname === "/messages") {
    return new Response(`${await request.text()}, from ${DEVICE_NAME}`);
  }
  if (request.method === "GET" && pathname === "/count") return new Response(numbers());
  return new Response("not found", { status: 404 });
};

/** A number a second, a line each, until the device wants no more. */
function numbers(): ReadableStream<Uint8Array> {
  const encoder = new TextEncoder();
  let timer: ReturnType<typeof setInterval>;
  let number = 0;
  return new ReadableStream<Uint8Array>({
    start(controller) {
      const next = () => controller.enqueue(encoder.encode(`${++number}\n`));
      next();
      timer = setInterval(next, 1000);
    },
    cancel: () => clearInterval(timer),
  });
}
