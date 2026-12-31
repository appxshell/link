// This computer as a host: whether devices can join it, an invitation for one, and those that have.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import { LinkHost } from "xshell-link";
import { Field, FieldContent, FieldDescription, FieldError, FieldLabel, Switch } from "xshell-ui";

import { DeviceList } from "./DeviceList";
import { inWords } from "./failures";
import { devices, hosting, startHosting, stopHosting } from "./hosting";
import { Invitation } from "./Invitation";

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
        <Invitation invite={() => LinkHost.invite()} />
        <DeviceList testID="devices" devices={devices()} onRemove={(device) => LinkHost.revoke(device.id)} />
      </If>
    </View>
  );
}
