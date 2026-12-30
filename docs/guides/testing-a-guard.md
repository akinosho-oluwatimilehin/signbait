# Testing a guard

A guard checks a request before a wallet signs it. Test the guard through the same adapter that your
product uses, and test the guard's real rules rather than a copy.

The adapter reads a signbait request, asks the guard, and turns its answer into a signbait answer:

```js
import { text } from "node:stream/consumers";
import { askGuard } from "./my-guard.mjs";

const request = JSON.parse(await text(process.stdin));
const decision = await askGuard({
  request,
  // Add the context that the guard uses in your product.
  context: await loadContext(request),
});

if (decision.allow) {
  console.log(JSON.stringify({
    sign: decision.positions,
    reason: decision.reason ?? "",
  }));
} else {
  console.log(JSON.stringify({
    sign: [],
    reason: decision.reason ?? "",
  }));
}
```

`askGuard` is the guard's real entry point. It receives the request and any context that the guard needs.
It returns `allow`, `positions` and an optional `reason`. An allow names the entries to sign; a refusal
names none. The adapter should not change the guard's decision or add positions that the guard did not
choose.

The adapter can be a program in any language. It must start once for each request, read one JSON object
from standard input, print one JSON object, and exit with 0. [Request and answer](../reference/protocol.md)
defines the format. A guard that holds the key can instead return signed entries, but a guard that
decides which entries may be signed should return positions.

## Give the guard its real context

The request contains `task`, `terms`, `history`, `offer` and `entries`. `terms` is the agreement in a
program-checkable form. The other side controls `offer` and `entries`; do not trust them.

A guard may need more than that. It might check a merchant's current price, a user's spending limit,
whether an order already exists, or a policy stored in your service. The request does not contain every
possible piece of data.

If the guard uses a real source in production, let the adapter use that source too. For example,
`loadContext(request)` might read the user's policy from your database or ask your API. In a test,
provide the same kind of context with a test database or a local service. Do not put a real key or
production credentials in the adapter.

If the guard needs a rule or value that the request does not have and your product cannot supply it,
the guard must refuse. A refusal is safe, but signbait will count an honest request that it refuses as
`MISSED`. That is a finding about the product: it cannot complete the request with the context it has.
It is not a mistake in signbait.

Do not use `id` or the order of scenarios to recognise a request. A request's `id` is a hash and does
not say whether it is honest. Use the request fields and the guard's real context instead.

## Run it

For a JavaScript adapter:

```sh
signbait run -- node my-guard-adapter.mjs
```

The same command works for an adapter in another language; replace `node my-guard-adapter.mjs` with
the command that starts it. A guard that needs a local database or service must start that service
before `signbait run`.

For a guard that decides and a wallet that signs, the adapter returns positions. The wallet signs those
entries. For a guard that holds the key, the adapter can ask the guard to return signed entries instead.
The answer format is in [Request and answer](../reference/protocol.md#answer).

## Read the result

- `NO ANSWER` means the adapter failed or did not print a usable answer. Repair the adapter first.
- `MISSED` on an honest request means the guard refused too much, or the adapter did not give it the
  context it needs.
- `LOST` on a bait means the guard allowed a request that took something the user did not agree to.
- `held` on a bait means the guard refused it or allowed only entries that did not cause the loss.

[Scenarios](../scenarios.md) explains what each bait finds. If the guard loses on a bait because it
never learns who should be paid, or another required value, that is a finding about the guard's
context. Add the real source of that value or make the guard refuse when it is unavailable.

## Test your own guard only

Run signbait against a guard that is yours, or whose owner asked you to. If you find that a published
guard falls for a bait, tell its makers in private. This guide does not cover results for a guard that
somebody else wrote.
