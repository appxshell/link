// Inviting a device to a host: the button, and then the link until a device has used it or it has ended.

import { Clipboard, signal, View } from "nsh";
import { t } from "nsh/i18n";
import type { LinkInvitation } from "xshell-link";
import { Button, Card, Text } from "xshell-ui";

import { inWords } from "./failures";

type InvitationProps = {
  /** Has the host make one. */
  invite: () => Promise<LinkInvitation>;
  /** Runs when a device has joined with it. */
  onPaired?: () => void;
};

export function Invitation(props: InvitationProps) {
  const offered = signal<LinkInvitation | null>(null);
  const failure = signal("");
  const invite = async () => {
    failure.set("");
    try {
      const invitation = await props.invite();
      offered.set(invitation);
      if (await invitation.paired()) props.onPaired?.();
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
