// Letting one device pair with this computer: the button, and then the code until a device has used it or it has ended.

import { Clipboard, signal, View } from "nsh";
import { t } from "nsh/i18n";
import { LinkHost, type PairingCode as Code } from "xshell-link-nsh";
import { Button, Card, Text } from "xshell-ui";

import { inWords } from "./failures";
import { QrCode } from "./QrCode";

export function PairingCode() {
  const shown = signal<Code | null>(null);
  const failure = signal("");
  const create = async () => {
    failure.set("");
    try {
      const code = await LinkHost.createCode();
      shown.set(code);
      await code.paired();
    } catch (error) {
      failure.set(inWords(error));
    }
    shown.set(null);
  };
  return (
    <View class="gap-2">
      <If when={shown() !== null} else={<Button label={t("code.create")} onPress={() => void create()} />}>
        <Card class="items-center gap-3 p-4">
          <QrCode class="size-64" text={shown()?.text ?? ""} accessibilityLabel={t("code.qr")} />
          <Text tone="muted">{t("code.keep_to_yourself")}</Text>
          <Text testID="pairing-code" role="caption" selectable class="self-stretch text-center">
            {shown()?.text}
          </Text>
          <View class="flex-row gap-2">
            <Button label={t("code.copy")} onPress={() => void Clipboard.writeText(shown()?.text ?? "")} />
            <Button variant="ghost" label={t("hosts.cancel")} onPress={() => shown()?.cancel()} />
          </View>
        </Card>
      </If>
      <If when={failure() !== ""}>
        <Text tone="destructive">{failure()}</Text>
      </If>
    </View>
  );
}
