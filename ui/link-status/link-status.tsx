// LinkStatus: whether a host can be reached now, and by which path.

import type { HostPresence } from "xshell-link";
import { Badge } from "xshell-ui";

import { presenceInWords } from "../words";

export type LinkStatusProps = {
  /** A joined host's `presence`. */
  presence: HostPresence;
  class?: string;
  testID?: string;
};

const TONES = { connecting: "neutral", online: "success", offline: "neutral", notPaired: "warning" } as const;

export function LinkStatus(props: LinkStatusProps) {
  return (
    <Badge
      label={presenceInWords(props.presence)}
      tone={TONES[props.presence.state]}
      class={props.class}
      testID={props.testID}
    />
  );
}
