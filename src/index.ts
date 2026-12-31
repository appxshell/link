// What NSH apps import. The Rust module does the work; here requests and answers get NSH's own `Request` and `Response`,
// which Rust can't make.

import { type Exchange, Link as native, type LinkModule } from "xshell-link/native";

export type { ClientOptions, FoundHost, HostPath, HostPresence, JoinedHost, LinkStream } from "xshell-link/native";

/** Answers that have no body, which `Response` insists on. */
const WITHOUT_BODY = new Set([204, 205, 304]);

/**
 * Sends an HTTP request to a joined host, as `fetch` sends one to a server: `path` is the path and query, such as
 * `"/tasks?open=1"`, and `init` is what `fetch` takes. Resolves with the answer once its head is there; its body can be
 * read as it comes.
 *
 * What the host's app says is a status, a refusal included. It throws an error with an `ERR_LINK_*` code when there is
 * no answer, because the host can't be reached or doesn't trust this device any more.
 */
async function fetch(host: string, path: string, init?: RequestInit): Promise<Response> {
  if (!path.startsWith("/")) throw new TypeError(`a path begins with "/": ${path}`);
  const request = new Request(`http://${host}${path}`, init);
  const { body, method, signal } = request;
  const url = new URL(request.url);
  const headers = [...request.headers].map(([name, value]) => ({ name, value }));
  const exchange = await native.exchange(host, {
    method,
    path: url.pathname + url.search,
    headers,
    hasBody: body !== null,
  });

  // What the app itself did to end it, which says more than that it ended.
  let given: { reason: unknown } | undefined;
  const giveUp = (reason: unknown) => {
    given ??= { reason };
    exchange.close();
  };
  const abort = () => giveUp(signal.reason);
  if (signal.aborted) abort();
  signal.addEventListener("abort", abort);
  const done = () => signal.removeEventListener("abort", abort);
  const failed = (error: unknown) => {
    done();
    return given ? given.reason : error;
  };

  if (body) send(body, exchange).catch(giveUp);
  try {
    const answer = await exchange.answer();
    const read = new ReadableStream<Uint8Array>(
      {
        async pull(controller) {
          try {
            const bytes = await exchange.read();
            if (bytes) return controller.enqueue(bytes);
            done();
            controller.close();
          } catch (error) {
            controller.error(failed(error));
          }
        },
        cancel() {
          done();
          exchange.close();
        },
      },
      // Nothing is taken from the host before the app reads.
      { highWaterMark: 0 },
    );
    return new Response(WITHOUT_BODY.has(answer.status) ? null : read, {
      status: answer.status,
      headers: answer.headers.map(({ name, value }): [string, string] => [name, value]),
    });
  } catch (error) {
    throw failed(error);
  }
}

/** Sends a body as it is read, for as long as the host wants it. */
async function send(body: ReadableStream<Uint8Array>, exchange: Exchange) {
  for await (const bytes of body) if (!(await exchange.send(bytes))) return;
  await exchange.finish();
}

/** Connects this app to a person's other devices, as a client of their hosts. */
export const Link: Omit<LinkModule, "exchange"> & { fetch: typeof fetch } = { ...native, fetch };
