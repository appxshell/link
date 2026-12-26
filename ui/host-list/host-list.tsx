// HostList: the hosts this device has joined, each with its presence and a way to forget it.

import { signal, View } from "nsh";
import { type JoinedHost, Link } from "xshell-link";
import { Button, Dialog, Icon, ListRow, Text } from "xshell-ui";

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
  const failure = signal<unknown>(null);
  const nameOf = (host: JoinedHost) => (props.app === undefined ? host.name : `${props.app} · ${host.name}`);
  const status = (host: JoinedHost) =>
    host.presence.state === "notPaired"
      ? `${presenceInWords(host.presence)}. ${words().joinWithNewLink}`
      : presenceInWords(host.presence);
  const stay = () => {
    failure.set(null);
    leaving.set(null);
  };
  const forget = async () => {
    const host = leaving();
    if (!host) return;
    try {
      await Link.forget(host.id);
    } catch (error) {
      failure.set(error);
      return;
    }
    stay();
    props.onForgotten?.(host);
  };
  return (
    <View class={props.class} testID={props.testID}>
      <If when={props.hosts.length === 0}>
        <Text tone="muted">{words().none}</Text>
      </If>
      <Each of={props.hosts} key={(host) => host.id}>
        {(host) => (
          <View class="flex-row items-center gap-1">
            <ListRow
              class="flex-1"
              title={nameOf(host())}
              subtitle={status(host())}
              leading={<Icon name="monitor" tone="muted" />}
              selected={props.selected === host().id}
              onPress={() => props.onSelect(host())}
            />
            <Button
              variant="ghost"
              label={words().forget}
              accessibilityLabel={`${words().forget}: ${nameOf(host())}`}
              onPress={() => leaving.set(host())}
            />
          </View>
        )}
      </Each>
      <Dialog
        role="alertdialog"
        testID="forget-question"
        open={leaving() !== null}
        onOpenChange={({ open }) => {
          if (!open) stay();
        }}
        title={words().forgetHost(leaving()?.name ?? "")}
        description={words().forgetMeans}
        footer={
          <>
            <Button label={words().cancel} onPress={stay} />
            <Button variant="destructive" label={words().forget} onPress={forget} />
          </>
        }
      >
        <If when={failure() !== null}>
          <Text tone="destructive">{failureInWords(failure())}</Text>
        </If>
      </Dialog>
    </View>
  );
}
