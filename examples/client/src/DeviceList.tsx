// The devices that have joined a host, each with its presence and a way to remove it.

import { signal, View } from "nsh";
import { t } from "nsh/i18n";
import type { PairedDevice } from "xshell-link";
import { AlertDialog, Button, ListGroup, ListRow, Text } from "xshell-ui";

import { inWords } from "./failures";
import { presenceInWords } from "./LinkStatus";

type DeviceListProps = {
  devices: PairedDevice[];
  /** Takes a device off the host's list, once the person has agreed. */
  onRemove: (device: PairedDevice) => Promise<unknown>;
  testID: string;
};

export function DeviceList(props: DeviceListProps) {
  const leaving = signal<PairedDevice | null>(null);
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
      <If when={props.devices.length === 0}>
        <Text tone="muted">{t("devices.none")}</Text>
      </If>
      <ListGroup>
        <Each of={props.devices} key={(device) => device.id}>
          {(device) => (
            <ListRow
              title={device().name}
              subtitle={presenceInWords(device().presence)}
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
