// This computer as a host: whether devices can join it, an invitation for one, and those that have.

import { Clipboard, signal, View } from "nsh";
import { t } from "nsh/i18n";
import { LinkHost, type LinkInvitation } from "xshell-link";
import { Button, Card, Field, FieldContent, FieldDescription, FieldError, FieldLabel, Switch, Text } from "xshell-ui";

import { DeviceList } from "./DeviceList";
import { inWords } from "./failures";
import { devices, hosting, startHosting, stopHosting } from "./hosting";

export function ThisComputer() {
  const changing = signal(false);
  const failure = signal("");
  const toggle = async (on: boolean) => {
    changing.set(true);
    failure.set("");
    try {
      await (on ? startHosting() : stopHosting());
    } catch (error) {
      failure.set(inWords(error));
    }
    changing.set(false);
  };
  return (
    <View class="gap-3">
      <Field orientation="horizontal">
        <FieldContent>
          <FieldLabel>{t("host.let_devices_join")}</FieldLabel>
          <FieldDescription>{t("host.while_open")}</FieldDescription>
          <FieldError>{failure() || undefined}</FieldError>
        </FieldContent>
        <Switch checked={hosting()} disabled={changing()} onChange={({ checked }) => void toggle(checked)} />
      </Field>
      <If when={hosting()}>
        <Invitation />
        <DeviceList testID="devices" devices={devices()} onRemove={(device) => LinkHost.revoke(device.id)} />
      </If>
    </View>
  );
}

function Invitation() {
  const offered = signal<LinkInvitation | null>(null);
  const failure = signal("");
  const invite = async () => {
    failure.set("");
    try {
      const invitation = await LinkHost.invite();
      offered.set(invitation);
      // Until a device has used it, or it has ended.
      await invitation.paired();
    } catch (error) {
      failure.set(inWords(error));
    }
    offered.set(null);
  };
  return (
    <View class="gap-2">
      <If when={offered() !== null} else={<Button label={t("host.invite")} onPress={() => void invite()} />}>
        <Card class="gap-3 p-4">
          <Text testID="invitation">{offered()?.link}</Text>
          <Text tone="muted">{t("host.keep_to_yourself")}</Text>
          <View class="flex-row gap-2">
            <Button label={t("host.copy")} onPress={() => void Clipboard.writeText(offered()?.link ?? "")} />
            <Button variant="ghost" label={t("hosts.cancel")} onPress={() => offered()?.cancel()} />
          </View>
        </Card>
      </If>
      <If when={failure() !== ""}>
        <Text tone="destructive">{failure()}</Text>
      </If>
    </View>
  );
}
