// The one screen: joining, the joined hosts, messages to the one picked, and this computer as a host.

import { platform, Scroll, View } from "nsh";
import { t } from "nsh/i18n";
import { Text } from "xshell-ui";

import { current, hosts, pick, startFailure } from "./connection";
import { HostList } from "./HostList";
import { Messages } from "./Messages";
import { PairDevice } from "./PairDevice";
import { PairingLinks } from "./PairingLinks";
import { ThisComputer } from "./ThisComputer";

export function Home() {
  // A phone leaves its devices as soon as the app leaves the screen.
  const onPhone = platform.os === "ios" || platform.os === "android";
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
        <If when={!onPhone}>
          <View class="gap-2">
            <Text role="title" headingLevel={2}>
              {t("this_computer")}
            </Text>
            <ThisComputer />
          </View>
        </If>
      </View>
    </Scroll>
  );
}
