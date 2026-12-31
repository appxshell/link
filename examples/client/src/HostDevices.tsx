// The devices of a joined host, managed from this one: the list, asked for when the host comes online, and a way to remove
// each.

import { computed, effect, signal, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import { type JoinedHost, Link, type PairedDevice } from "xshell-link-nsh";
import { Button, Text } from "xshell-ui";

import { DeviceList } from "./DeviceList";
import { inWords } from "./failures";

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
  const online = computed(() => props.host.presence.state === "online");
  effect(() => {
    if (online()) untracked(() => void load());
  });
  const remove = async (device: PairedDevice) => {
    await Link.revokeOn(props.host.id, device.id);
    // Without this device the host answers no more.
    if (device.id === self()) devices.set(null);
    else await load();
  };
  return (
    <View class="gap-2">
      <View class="flex-row items-center justify-between gap-2">
        <Text role="title" headingLevel={2} class="flex-1">
          {t("devices.title")}
        </Text>
        <Button variant="ghost" label={t("devices.refresh")} disabled={!online()} onPress={() => void load()} />
      </View>
      <If when={devices() === null && failure() === "" && !online()}>
        <Text tone="muted">{t("devices.when_online")}</Text>
      </If>
      <If when={failure() !== ""}>
        <Text tone="destructive">{failure()}</Text>
      </If>
      <If when={devices() !== null}>
        <DeviceList testID="host-devices" devices={devices() ?? []} self={self()} onRemove={remove} />
      </If>
    </View>
  );
}
