// The hosts this device is paired with, each with its presence. Pressing one opens its page.

import { t } from "nsh/i18n";
import type { JoinedHost } from "xshell-link-nsh";
import { Card, Icon, ListGroup, ListRow } from "xshell-ui";

import { presenceInWords } from "./LinkStatus";

type HostListProps = {
  /** As the accessor of `Link.hosts()` gives them. */
  hosts: JoinedHost[];
  /** Runs when the person picks a host. */
  onSelect: (host: JoinedHost) => void;
};

export function HostList(props: HostListProps) {
  const status = (host: JoinedHost) =>
    host.presence.state === "notPaired"
      ? `${presenceInWords(host.presence)}. ${t("hosts.pair_again")}`
      : presenceInWords(host.presence);
  return (
    <Card>
      <ListGroup testID="hosts">
        <Each of={props.hosts} key={(host) => host.id}>
          {(host) => (
            <ListRow
              title={host().name}
              subtitle={status(host())}
              leading={<Icon name="monitor" tone="muted" />}
              trailing={<Icon name="chevron-right" tone="muted" />}
              onPress={() => props.onSelect(host())}
            />
          )}
        </Each>
      </ListGroup>
    </Card>
  );
}
