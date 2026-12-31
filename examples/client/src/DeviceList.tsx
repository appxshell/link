// The devices that have joined a host, each with its presence and a way to remove it.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import type { PairedDevice } from "xshell-link-nsh";
import { AlertDialog, Button, Card, ListGroup, ListRow, Text } from "xshell-ui";

import { inWords } from "./failures";
import { presenceInWords } from "./LinkStatus";

type DeviceListProps = {
  devices: PairedDevice[];
  /** The `id` of this device, when it can be among them. */
  self?: string;
  /** Takes a device off the host's list, once the person has agreed. */
  onRemove: (device: PairedDevice) => Promise<unknown>;
  testID: string;
};

export function DeviceList(props: DeviceListProps) {
  const leaving = signal<PairedDevice | null>(null);
  const status = (device: PairedDevice) =>
    device.id === props.self
      ? `${t("devices.this_one")} · ${presenceInWords(device.presence)}`
      : presenceInWords(device.presence);
  const remove = async () => {
    const device = leaving();
    if (!device) return;
    try {
      await props.onRemove(device);
    } catch (error) {
      throw new Error(inWords(error), { cause: error });
    }
  };
  return (
    <View testID={props.testID}>
      <If when={props.devices.length > 0} else={<Text tone="muted">{t("devices.none")}</Text>}>
        <Card>
          <ListGroup>
            <Each of={props.devices} key={(device) => device.id}>
              {(device) => (
                <ListRow
                  title={device().name}
                  subtitle={status(device())}
                  trailing={
                    <Button
                      variant="ghost"
                      label={t("devices.remove")}
                      accessibilityLabel={`${t("devices.remove")}: ${device().name}`}
                      onPress={() => leaving.set(device())}
                    />
                  }
                />
              )}
            </Each>
          </ListGroup>
        </Card>
      </If>
      <AlertDialog
        testID="remove-question"
        open={leaving() !== null}
        onOpenChange={() => leaving.set(null)}
        title={t("devices.remove_device", { device: leaving()?.name ?? "" })}
        description={t("devices.remove_means")}
        confirmLabel={t("devices.remove")}
        cancelLabel={t("hosts.cancel")}
        destructive
        onConfirm={remove}
      />
    </View>
  );
}
