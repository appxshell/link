// Requests and answers as NSH's own `Request` and `Response`, which Rust can't make. The Rust module moves the bytes.

import { type IncomingRequest, Link as link, LinkHost as host, type PairedDevice } from "xshell-link-nsh/native";

/** Answers that have no body, which `Response` insists on. */
const WITHOUT_BODY = new Set([204, 205, 304]);

/** What brings a body in, piece by piece, and what takes one out. */
type Source = { read: () => Promise<Uint8Array | null> };
type Sink = { send: (bytes: Uint8Array) => Promise<boolean>; finish: () => Promise<void> };

/**
 * Sends an HTTP request to a joined host, as `fetch` sends one to a server: `path` is the path and query, such as
 * `"/tasks?open=1"`, and `init` is what `fetch` takes. Resolves with the answer once its head is there; its body can be
 * read as it comes.
 *
 * What the host's app says is a status, a refusal included. It throws an error with an `ERR_LINK_*` code when there is
 * no answer, because the host can't be reached or doesn't trust this device any more.
 */
export async function fetch(hostId: string, path: string, init?: RequestInit): Promise<Response> {
  if (!path.startsWith("/")) throw new TypeError(`a path begins with "/": ${path}`);
  const request = new Request(`http://${hostId}${path}`, init);
  const { body, method, signal } = request;
  const url = new URL(request.url);
  const exchange = await link.exchange(hostId, {
    method,
    path: url.pathname + url.search,
    headers: toList(request.headers),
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

  if (body) send(body.getReader(), exchange).catch(giveUp);
  try {
    const head = await exchange.answer();
    const coming = toStream(exchange, {
      onEnd: done,
      onCancel: () => {
        done();
        exchange.close();
      },
      onError: failed,
    });
    return new Response(WITHOUT_BODY.has(head.status) ? null : coming, {
      status: head.status,
      headers: toPairs(head.headers),
    });
  } catch (error) {
    throw failed(error);
  }
}

/** Answers one request of a paired device. */
export type LinkHandler = (request: Request, device: PairedDevice) => Response | Promise<Response>;

let handler: LinkHandler | undefined;

/**
 * Answers the devices' requests with `handler` from now on, in place of the one before. Until it is called, and again
 * after `stop`, a request gets status 503. Call it once `start` has resolved.
 *
 * `device` is the one that asks. It has paired; what it may do is the app's to say. The request's `signal` aborts when
 * the device gives the request up or is gone. When `handler` throws, the device gets status 500, and the error is
 * reported as one that nobody caught.
 */
export async function serve(answering: LinkHandler): Promise<void> {
  // Throws when no host runs.
  await host.id();
  handler = answering;
  void takeRequests(answering);
}

/** Answers until the host stops, or until another call of `serve` does it. */
async function takeRequests(answering: LinkHandler) {
  for (;;) {
    // eslint-disable-next-line no-await-in-loop -- one after another, as they come
    const incoming = await host.nextRequest().catch(() => null);
    if (!incoming) return;
    void answer(incoming, handler ?? answering);
    if (handler !== answering) return;
  }
}

async function answer(incoming: IncomingRequest, answering: LinkHandler) {
  const givingUp = new AbortController();
  let sending: ReadableStreamDefaultReader<Uint8Array> | undefined;
  void incoming.givenUp().then((givenUp) => {
    if (!givenUp) return;
    givingUp.abort();
    sending?.cancel().catch(() => {});
  });
  try {
    const response = await answering(toRequest(incoming, givingUp.signal), incoming.device);
    const { body, headers, status } = response;
    incoming.answer({ status, headers: toList(headers), hasBody: body !== null });
    if (!body) return;
    sending = body.getReader();
    if (givingUp.signal.aborted) await sending.cancel();
    else await send(sending, incoming);
  } catch (error) {
    // Status 500, or an answer that breaks off.
    incoming.close();
    if (!givingUp.signal.aborted) throw error;
  }
}

function toRequest(incoming: IncomingRequest, signal: AbortSignal): Request {
  const { method } = incoming;
  const headers = new Headers(toPairs(incoming.headers));
  // `Request` allows these none.
  const hasBody = incoming.hasBody && method !== "GET" && method !== "HEAD";
  return new Request(`http://${headers.get("host") ?? "host"}${incoming.path}`, {
    method,
    headers,
    signal,
    ...(hasBody && { body: toStream(incoming, { onCancel: () => {} }), duplex: "half" as const }),
  });
}

type Ends = { onEnd?: () => void; onCancel: () => void; onError?: (error: unknown) => unknown };

/** A body as it comes in. Nothing is taken from the other side before somebody reads. */
function toStream(source: Source, { onEnd, onCancel, onError }: Ends): ReadableStream<Uint8Array> {
  return new ReadableStream<Uint8Array>(
    {
      async pull(controller) {
        try {
          const bytes = await source.read();
          if (bytes) return controller.enqueue(bytes);
          onEnd?.();
          controller.close();
        } catch (error) {
          controller.error(onError ? onError(error) : error);
        }
      },
      cancel: onCancel,
    },
    { highWaterMark: 0 },
  );
}

/** Sends a body as it is read, for as long as the other side wants it. */
async function send(body: ReadableStreamDefaultReader<Uint8Array>, sink: Sink) {
  for (;;) {
    // eslint-disable-next-line no-await-in-loop -- the next bytes come after these
    const { done, value } = await body.read();
    if (done) return sink.finish();
    // eslint-disable-next-line no-await-in-loop -- the same
    if (!(await sink.send(value))) return body.cancel();
  }
}

type HeaderList = { name: string; value: string }[];

const toList = (headers: Headers): HeaderList => [...headers].map(([name, value]) => ({ name, value }));
const toPairs = (headers: HeaderList) => headers.map(({ name, value }): [string, string] => [name, value]);
