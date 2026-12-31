// The hosts this device has joined, each with its presence and a way to forget it.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import { type JoinedHost, Link } from "xshell-link";
import { AlertDialog, Button, Icon, ListGroup, ListRow, Text } from "xshell-ui";

import { inWords } from "./failures";
import { presenceInWords } from "./LinkStatus";

type HostListProps = {
  /** As the accessor of `Link.hosts()` gives them. */
  hosts: JoinedHost[];
  /** The `id` of the host that the app shows now. */
  selected?: string;
  /** Runs when the person picks a host. */
  onSelect: (host: JoinedHost) => void;
};

export function HostList(props: HostListProps) {
  const leaving = signal<JoinedHost | null>(null);
  const status = (host: JoinedHost) =>
    host.presence.state === "notPaired"
      ? `${presenceInWords(host.presence)}. ${t("hosts.join_with_new_link")}`
      : presenceInWords(host.presence);
  const forget = async () => {
    const host = leaving();
    if (!host) return;
    try {
      await Link.forget(host.id);
    } catch (error) {
      throw new Error(inWords(error), { cause: error });
    }
  };
  return (
    <View>
      <If when={props.hosts.length === 0}>
        <Text tone="muted">{t("hosts.none")}</Text>
      </If>
      <ListGroup>
        <Each of={props.hosts} key={(host) => host.id}>
          {(host) => (
            <ListRow
              title={host().name}
              subtitle={status(host())}
              leading={<Icon name="monitor" tone="muted" />}
              trailing={
                <Button
                  variant="ghost"
                  label={t("hosts.forget")}
                  accessibilityLabel={`${t("hosts.forget")}: ${host().name}`}
                  onPress={() => leaving.set(host())}
                />
              }
              selected={props.selected === host().id}
              onPress={() => props.onSelect(host())}
            />
          )}
        </Each>
      </ListGroup>
      <AlertDialog
        testID="forget-question"
        open={leaving() !== null}
        onOpenChange={() => leaving.set(null)}
        title={t("hosts.forget_host", { host: leaving()?.name ?? "" })}
        description={t("hosts.forget_means")}
        confirmLabel={t("hosts.forget")}
        cancelLabel={t("hosts.cancel")}
        destructive
        onConfirm={forget}
      />
    </View>
  );
}
