// Whether a host can be reached, for a person to read.

import type { HostPresence } from "xshell-link";

/** A host's presence in words, with the path and the round trip when it is online. */
export function presenceInWords(presence: HostPresence): string {
  switch (presence.state) {
    case "connecting":
      return "Connecting…";
    case "online":
      return `Online, ${presence.path}, ${presence.roundTrip} ms`;
    case "offline":
      return "Offline";
    case "notPaired":
      return "It has removed this device";
  }
}
