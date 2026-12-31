// The page of one computer: whether it can be reached, something to try with it, its devices, and at the end forgetting it.

import { Scroll, signal, View } from "nsh";
import { NavPage } from "nsh/base";
import { t } from "nsh/i18n";
import { type JoinedHost, Link } from "xshell-link-nsh";
import { AlertDialog, Button, Icon, IconButton, Text } from "xshell-ui";

import { hosts } from "./connection";
import { ON_PHONE } from "./device";
import { inWords } from "./failures";
import { HostDevices } from "./HostDevices";
import { LinkStatus } from "./LinkStatus";
import { Messages } from "./Messages";
import { pages } from "./navigation";

export function HostPage(props: { id: string }) {
  const host = () => hosts().find(({ id }) => id === props.id);
  return (
    <NavPage title={host()?.name ?? ""}>
      <Scroll testID="host" class="bg-layer-base-bg flex-1" keyboardShouldPersistTaps="handled">
        <View class="w-full max-w-xl gap-8 self-center p-4 pb-[calc(env(safe-area-inset-bottom)+1rem)]">
          <If when={host()}>
            {(shown) => (
              <>
                <View class="gap-2">
                  <If when={!ON_PHONE}>
                    <View class="flex-row items-center gap-2">
                      <IconButton
                        variant="ghost"
                        icon={<Icon name="chevron-left" />}
                        accessibilityLabel={t("hosts.back")}
                        onPress={() => pages.pop()}
                      />
                      <Text role="headline" headingLevel={1} class="flex-1">
                        {shown().name}
                      </Text>
                    </View>
                  </If>
                  <View class="flex-row">
                    <LinkStatus testID="status" presence={shown().presence} />
                  </View>
                  <If when={shown().presence.state === "notPaired"}>
                    <Text tone="muted">{t("hosts.pair_again")}</Text>
                  </If>
                </View>
                <Messages host={shown()} />
                <HostDevices host={shown()} />
                <Forget host={shown()} />
              </>
            )}
          </If>
        </View>
      </Scroll>
    </NavPage>
  );
}

function Forget(props: { host: JoinedHost }) {
  const asking = signal(false);
  const forget = async () => {
    try {
      await Link.forget(props.host.id);
    } catch (error) {
      throw new Error(inWords(error), { cause: error });
    }
    pages.popToRoot();
  };
  return (
    <View class="items-start">
      <Button label={t("hosts.forget")} onPress={() => asking.set(true)} />
      <AlertDialog
        testID="forget-question"
        open={asking()}
        onOpenChange={() => asking.set(false)}
        title={t("hosts.forget_host", { host: props.host.name })}
        description={t("hosts.forget_means")}
        confirmLabel={t("devices.remove")}
        cancelLabel={t("hosts.cancel")}
        destructive
        onConfirm={forget}
      />
    </View>
  );
}
