// The question before this device joins a host, which every way to join goes through: anyone can make a link that leads to
// their own host. The same dialog then waits for the host, and says why it didn't work.

import { cleanup, signal } from "nsh";
import { type JoinedHost, Link } from "xshell-link";
import { Button, Dialog, Text } from "xshell-ui";

import { codeOf, failureInWords, words } from "../words";

type Question = { link: string; hostId: string; asker: symbol };

// All questions, in every window. Only the first is shown: a link that comes while the person is being asked waits, and
// never takes the place of the one they are about to answer.
const questions = signal<Question[]>([]);
const joined = await Link.hosts();

/** The failures after which the same link may still work. */
const WORTH_ANOTHER_TRY = new Set(["ERR_LINK_UNREACHABLE", "ERR_LINK_HOST_FAILED", "ERR_LINK_NOT_SAVED"]);

/**
 * Asks through the `JoinQuestion` that has this asker; once for a link that is already waiting, as when it was scanned
 * twice. Throws when `link` is no pairing link.
 */
export function askToJoin(link: string, asker: symbol): void {
  const hostId = Link.hostOf(link);
  if (questions().some((question) => question.link === link)) return;
  questions.update((all) => [...all, { link, hostId, asker }]);
}

export function JoinQuestion(props: { asker: symbol; onJoined?: ((host: JoinedHost) => void) | undefined }) {
  const failure = signal<unknown>(null);
  const joining = signal(false);
  const shown = () => {
    const first = questions()[0];
    return first?.asker === props.asker ? first : undefined;
  };
  // The question stays as it was asked: while it joins, and while the dialog closes, the host is on the list already.
  let known: string | undefined;
  const title = () => {
    const question = shown();
    if (question && !joining()) known = joined().find((host) => host.id === question.hostId)?.name;
    return known === undefined ? words().joinThis : words().joinAgain(known);
  };
  const next = () => {
    failure.set(null);
    questions.update((all) => all.slice(1));
  };
  const end = () => {
    if (!joining()) next();
  };
  const join = async () => {
    const question = shown();
    if (!question || joining()) return;
    joining.set(true);
    failure.set(null);
    let host: JoinedHost;
    try {
      host = await Link.pair(question.link);
    } catch (error) {
      joining.set(false);
      failure.set(error);
      return;
    }
    next();
    joining.set(false);
    props.onJoined?.(host);
  };
  const { asker } = props;
  cleanup(() => questions.update((all) => all.filter((question) => question.asker !== asker)));

  const failed = () => failure() !== null;
  const mayTryAgain = () => !failed() || WORTH_ANOTHER_TRY.has(codeOf(failure()));
  return (
    <Dialog
      role="alertdialog"
      testID="join-question"
      open={shown() !== undefined}
      closeOnEscape={!joining()}
      onOpenChange={({ open }) => {
        if (!open) end();
      }}
      title={title()}
      description={words().joinOnlyIfTrusted}
      footer={
        // The first has the focus, so a key that was meant for something else joins nothing.
        <>
          <Button label={failed() ? words().close : words().notNow} disabled={joining()} onPress={end} />
          <If when={mayTryAgain()}>
            <Button variant="primary" label={failed() ? words().tryAgain : words().join} onPress={join} />
          </If>
        </>
      }
    >
      <If when={failed()}>
        <Text tone="destructive" testID="join-failure">
          {failureInWords(failure())}
        </Text>
      </If>
    </Dialog>
  );
}
