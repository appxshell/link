// The computers this device is paired with. Pairing with the first is all there is to do before; for another it waits
// behind a button.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import type { JoinedHost } from "xshell-link-nsh";
import { Icon, IconButton, Sheet, Text } from "xshell-ui";

import { hosts, started, startFailure } from "./connection";
import { HostList } from "./HostList";
import { showHost } from "./navigation";
import { PairDevice } from "./PairDevice";

export function MyComputers() {
  const adding = signal(false);
  const none = () => hosts().length === 0;
  const paired = (host: JoinedHost) => {
    adding.set(false);
    showHost(host);
  };
  // Not before it is known: a person with computers would see for a moment that there are none.
  return (
    <If when={started()}>
      <View class="gap-3">
        <View class="flex-row items-center justify-between gap-2">
          <Text role="headline" headingLevel={1} class="flex-1">
            {none() ? t("pair.title") : t("hosts.title")}
          </Text>
          <If when={!none() && startFailure() === ""}>
            <IconButton
              variant="ghost"
              icon={<Icon name="plus" />}
              accessibilityLabel={t("pair.another")}
              onPress={() => adding.set(true)}
            />
          </If>
        </View>
        <If when={startFailure() !== ""}>
          <Text tone="destructive">{startFailure()}</Text>
        </If>
        <If when={none()} else={<HostList hosts={hosts()} onSelect={showHost} />}>
          <If when={startFailure() === ""}>
            <Text tone="muted">{t("pair.how")}</Text>
            <PairDevice onPaired={paired} />
          </If>
        </If>
        <Sheet
          testID="pair-another"
          open={adding()}
          onOpenChange={({ open }) => adding.set(open)}
          title={t("pair.another")}
          description={t("pair.how")}
        >
          <PairDevice onPaired={paired} />
        </Sheet>
      </View>
    </If>
  );
}
