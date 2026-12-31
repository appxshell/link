// What NSH apps import: the Rust module, with requests that use NSH's own `Request` and `Response`.

import { Link as link, LinkHost as host, type LinkHostModule, type LinkModule } from "xshell-link/native";

import { fetch, serve } from "./http";

export type { LinkHandler } from "./http";
export type {
  ClientOptions,
  DevicePlatform,
  DevicePresence,
  FoundHost,
  HostOptions,
  HostPresence,
  IncomingStream,
  InvitationOptions,
  JoinedHost,
  LinkInvitation,
  LinkPath,
  LinkStream,
  PairedDevice,
} from "xshell-link/native";

/** Connects this app to a person's other devices, as a client of their hosts. */
export const Link: Omit<LinkModule, "exchange"> & { fetch: typeof fetch } = { ...link, fetch };

/** Lets a person's other devices connect to this app, as their host. */
export const LinkHost: Omit<LinkHostModule, "nextRequest"> & { serve: typeof serve } = { ...host, serve };
