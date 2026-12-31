// This computer as a host: whether devices can connect to it, a pairing code for one, those that have paired, and last
// its relay, which is set once.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import { LinkHost } from "xshell-link-nsh";
import {
  Card,
  Collapsible,
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Switch,
} from "xshell-ui";

import { DeviceList } from "./DeviceList";
import { inWords } from "./failures";
import { devices, hosting, isRelay, relay, startHosting, stopHosting } from "./hosting";
import { PairingCode } from "./PairingCode";

export function ThisComputer() {
  const changing = signal(false);
  const failure = signal("");
  const entered = signal(relay());
  const choosing = signal(false);
  const toggle = async (on: boolean) => {
    failure.set("");
    const address = entered().trim();
    if (on && address !== "" && !isRelay(address)) {
      choosing.set(true);
      return failure.set(t("host.no_relay_address"));
    }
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
          <FieldLabel>{t("host.let_devices_connect")}</FieldLabel>
          <FieldDescription>{t("host.while_open")}</FieldDescription>
          <FieldError>{failure() || undefined}</FieldError>
        </FieldContent>
        <Switch checked={hosting()} disabled={changing()} onChange={({ checked }) => void toggle(checked)} />
      </Field>
      <If when={hosting()}>
        <PairingCode />
        <DeviceList testID="devices" devices={devices()} onRemove={(device) => LinkHost.revoke(device.id)} />
      </If>
      <Card>
        <Collapsible
          testID="relay"
          title={t("host.relay")}
          subtitle={entered().trim() || t("host.no_relay")}
          open={choosing()}
          onOpenChange={({ open }) => choosing.set(open)}
        >
          <Field>
            <FieldLabel>{t("host.relay_address")}</FieldLabel>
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
        </Collapsible>
      </Card>
    </View>
  );
}
