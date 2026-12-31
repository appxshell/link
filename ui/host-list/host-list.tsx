// HostList: the hosts this device has joined, each with its presence and a way to forget it.

import { signal, View } from "nsh";
import { type JoinedHost, Link } from "xshell-link";
import { AlertDialog, Button, Icon, ListGroup, ListRow, Text } from "xshell-ui";

import { failureInWords, presenceInWords, words } from "../words";

export type HostListProps = {
  /** The joined hosts, as the accessor of `Link.hosts()` gives them. */
  hosts: JoinedHost[];
  /** The `id` of the host that the app shows now. */
  selected?: string;
  /** Runs when the person picks a host. */
  onSelect: (host: JoinedHost) => void;
  /** Runs once the person has forgotten a host. */
  onForgotten?: (host: JoinedHost) => void;
  /** The app's name, put before each host's, to tell this app's host from another app's on the same computer. */
  app?: string;
  class?: string;
  testID?: string;
};

export function HostList(props: HostListProps) {
  const leaving = signal<JoinedHost | null>(null);
  const nameOf = (host: JoinedHost) => (props.app === undefined ? host.name : `${props.app} · ${host.name}`);
  const status = (host: JoinedHost) =>
    host.presence.state === "notPaired"
      ? `${presenceInWords(host.presence)}. ${words().joinWithNewLink}`
      : presenceInWords(host.presence);
  const forget = async () => {
    const host = leaving();
    if (!host) return;
    try {
      await Link.forget(host.id);
    } catch (error) {
      throw new Error(failureInWords(error), { cause: error });
    }
  };
  return (
    <View class={props.class} testID={props.testID}>
      <If when={props.hosts.length === 0}>
        <Text tone="muted">{words().none}</Text>
      </If>
      <ListGroup>
        <Each of={props.hosts} key={(host) => host.id}>
          {(host) => (
            <ListRow
              title={nameOf(host())}
              subtitle={status(host())}
              leading={<Icon name="monitor" tone="muted" />}
              trailing={
                <Button
                  variant="ghost"
                  label={words().forget}
                  accessibilityLabel={`${words().forget}: ${nameOf(host())}`}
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
        onOpenChange={({ reason }) => {
          const host = leaving();
          leaving.set(null);
          if (host && reason === "confirm") props.onForgotten?.(host);
        }}
        title={words().forgetHost(leaving()?.name ?? "")}
        description={words().forgetMeans}
        confirmLabel={words().forget}
        cancelLabel={words().cancel}
        destructive
        onConfirm={forget}
      />
    </View>
  );
}
