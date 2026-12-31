// The one screen: joining, the joined hosts, and messages to the one picked.

import { Scroll, View } from "nsh";
import { t } from "nsh/i18n";
import { Text } from "xshell-ui";

import { current, hosts, pick, startFailure } from "./connection";
import { HostList } from "./HostList";
import { Messages } from "./Messages";
import { PairDevice } from "./PairDevice";
import { PairingLinks } from "./PairingLinks";

export function Home() {
  return (
    <Scroll class="bg-layer-base-bg flex-1">
      <View class="w-full max-w-xl gap-6 self-center p-4 pt-[calc(env(safe-area-inset-top)+1rem)] pb-[calc(env(safe-area-inset-bottom)+1rem)]">
        <PairingLinks onJoined={pick} />
        <Text role="headline" headingLevel={1}>
          {t("join")}
        </Text>
        <If when={startFailure() === ""} else={<Text tone="destructive">{startFailure()}</Text>}>
          <PairDevice onJoined={pick} />
        </If>
        <View class="gap-2">
          <Text role="title" headingLevel={2}>
            {t("joined")}
          </Text>
          <HostList hosts={hosts()} selected={current()?.id} onSelect={pick} />
        </View>
        <Each of={hosts().filter((host) => host.id === current()?.id)} key={(host) => host.id}>
          {(host) => <Messages host={host()} />}
        </Each>
      </View>
    </Scroll>
  );
}
