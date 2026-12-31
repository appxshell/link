// The devices of a joined host, managed from this one: the list, an invitation for another, and a way to remove each.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import { type JoinedHost, Link, type PairedDevice } from "xshell-link";
import { Button, Text } from "xshell-ui";

import { DeviceList } from "./DeviceList";
import { inWords } from "./failures";
import { Invitation } from "./Invitation";

export function HostDevices(props: { host: JoinedHost }) {
  const devices = signal<PairedDevice[] | null>(null);
  const self = signal("");
  const failure = signal("");
  // The host tells of no changes, so this asks again after each of its own.
  const load = async () => {
    failure.set("");
    try {
      self.set(await Link.id());
      devices.set(await Link.devicesOf(props.host.id));
    } catch (error) {
      devices.set(null);
      failure.set(inWords(error));
    }
  };
  const remove = async (device: PairedDevice) => {
    await Link.revokeOn(props.host.id, device.id);
    // Without this device the host answers no more.
    if (device.id === self()) devices.set(null);
    else await load();
  };
  return (
    <View class="gap-2">
      <Button
        label={devices() ? t("devices.refresh") : t("devices.show")}
        disabled={props.host.presence.state !== "online"}
        onPress={() => void load()}
      />
      <If when={failure() !== ""}>
        <Text tone="destructive">{failure()}</Text>
      </If>
      <If when={devices() !== null}>
        <DeviceList testID="host-devices" devices={devices() ?? []} self={self()} onRemove={remove} />
        <Invitation invite={() => Link.inviteTo(props.host.id)} onPaired={() => void load()} />
      </If>
    </View>
  );
}
