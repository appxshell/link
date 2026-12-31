// This computer as a host: whether devices can join it, an invitation for one, and those that have.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import { LinkHost } from "xshell-link";
import { Field, FieldContent, FieldDescription, FieldError, FieldLabel, Input, Switch } from "xshell-ui";

import { DeviceList } from "./DeviceList";
import { inWords } from "./failures";
import { devices, hosting, isRelay, relay, startHosting, stopHosting } from "./hosting";
import { Invitation } from "./Invitation";

export function ThisComputer() {
  const changing = signal(false);
  const failure = signal("");
  const entered = signal(relay());
  const toggle = async (on: boolean) => {
    failure.set("");
    const address = entered().trim();
    if (on && address !== "" && !isRelay(address)) return failure.set(t("host.no_relay_address"));
    changing.set(true);
    try {
      await (on ? startHosting(address) : stopHosting());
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
      <Field>
        <FieldLabel>{t("host.relay")}</FieldLabel>
        <Input
          value={entered()}
          placeholder="https://relay.example.com"
          disabled={hosting() || changing()}
          autoCapitalize="none"
          autoCorrect={false}
          onChange={({ value }) => entered.set(value)}
        />
        <FieldDescription>{hosting() ? t("host.relay_while_off") : t("host.relay_for")}</FieldDescription>
      </Field>
      <If when={hosting()}>
        <Invitation invite={() => LinkHost.invite()} />
        <DeviceList testID="devices" devices={devices()} onRemove={(device) => LinkHost.revoke(device.id)} />
      </If>
    </View>
  );
}
