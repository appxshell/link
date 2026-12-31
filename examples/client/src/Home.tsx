// The first screen. On a phone the computers it is paired with, or how to pair with one. On a computer first what others
// need of it, since that is where they get their pairing code.

import { Scroll, View } from "nsh";
import { NavPage } from "nsh/base";
import { t } from "nsh/i18n";
import { Text } from "xshell-ui";

import { ON_PHONE } from "./device";
import { MyComputers } from "./MyComputers";
import { ThisComputer } from "./ThisComputer";

export function Home() {
  return (
    <NavPage headerVisible={false}>
      <Scroll testID="home" class="bg-layer-base-bg flex-1" keyboardShouldPersistTaps="handled">
        <View class="w-full max-w-xl gap-8 self-center p-4 pt-[calc(env(safe-area-inset-top)+1rem)] pb-[calc(env(safe-area-inset-bottom)+1rem)]">
          {/* A phone would leave its devices as soon as the app leaves the screen. */}
          <If when={!ON_PHONE}>
            <View class="gap-3">
              <Text role="headline" headingLevel={1}>
                {t("host.title")}
              </Text>
              <ThisComputer />
            </View>
          </If>
          <MyComputers />
        </View>
      </Scroll>
    </NavPage>
  );
}
