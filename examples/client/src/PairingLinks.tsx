// Takes the pairing links that open the app, wherever the person is in it.

import { cleanup, UrlScheme } from "nsh";
import type { JoinedHost } from "xshell-link";

import { askToJoin, JoinQuestion } from "./JoinQuestion";

export function PairingLinks(props: { onJoined: (host: JoinedHost) => void }) {
  const asker = Symbol("PairingLinks");
  const stop = UrlScheme.on("open", ({ url }) => {
    try {
      askToJoin(url, asker);
    } catch {
      // Another link of the app's own.
    }
  });
  cleanup(stop);
  return <JoinQuestion asker={asker} onJoined={props.onJoined} />;
}
