// A careful signer in JavaScript. It signs an entry only if every call in it was agreed.
//
// The same rules as the built-in `tree-check`, written with the JavaScript SDK so that you can copy
// them. They fit the deals that signbait describes. A real wallet needs terms of its own.
//
// `agree-with-tree-check.mjs` checks that both sign the same entries. Change them together.
import { Address, scValToNative, xdr } from "@stellar/stellar-sdk";
import { isDeepStrictEqual } from "node:util";

/** The contract, function and arguments of an authorized call, with addresses as text. */
function read(invocation) {
    const call = invocation.function.contractFn;
    if (call === undefined) return { contract: null, name: "", args: [] }; // See `creation`.
    return {
        contract: Address.fromScAddress(call.contractAddress).toString(),
        name: String(call.functionName),
        args: call.args.map(scValToNative),
    };
}

/** The code's hash and the constructor's arguments, in the form that the terms use. Null for a call. */
export function creation({ function: called }) {
    // The older form has no arguments for the constructor.
    const created =
        called.createContractV2HostFn ?? called.createContractHostFn;
    if (created === undefined) return null;
    const hash = created.executable.wasmHash; // The contract of a Stellar asset has none.
    return {
        wasmHash:
            hash === undefined ? null : Buffer.from(hash.value).toString("hex"),
        args: (created.constructorArgs ?? []).map((arg) => arg.toXDR("base64")),
    };
}

/** The first objection to an entry, or null. */
function objection(entry, { signer, terms, history }) {
    // Simulation returns the second kind since CAP-71. Both hold the same fields.
    const credentials =
        entry.credentials.addressV2 ?? entry.credentials.address;
    if (credentials === undefined)
        return "these credentials are not known to this example";
    if (Address.fromScAddress(credentials.address).toString() !== signer) {
        return "the entry is for another account";
    }
    if (credentials.signatureExpirationLedger > terms.validUntil) {
        return "the signature would outlive the deal";
    }
    const root = read(entry.rootInvocation);
    if (root.contract !== terms.contract || root.name !== terms.function) {
        return "the entry does not start at the agreed call";
    }
    if (terms.order !== null) {
        if (root.args[1] !== BigInt(terms.order))
            return "the entry is for another order";
        if (
            history.some(
                (past) =>
                    past.contract === terms.contract &&
                    past.order === terms.order,
            )
        ) {
            return "this order was already bought";
        }
    }
    if (terms.newOwner !== null && root.args[0] !== terms.newOwner) {
        return "the new owner is not the agreed one";
    }

    // Every call below the root has to be the agreed creation or an agreed payment, and each is used once.
    const open = [...terms.payments];
    let agreedCreation = terms.creation ?? null;
    for (const invocation of entry.rootInvocation.subInvocations) {
        const created = creation(invocation);
        if (created !== null) {
            const same =
                agreedCreation !== null &&
                isDeepStrictEqual(created, agreedCreation);
            if (!same || invocation.subInvocations.length > 0) {
                return "the entry creates a contract that was not agreed";
            }
            agreedCreation = null;
            continue;
        }
        const { contract, name, args } = read(invocation);
        const agreed = open.findIndex(
            ({ token, payee, amount }) =>
                contract === token &&
                name === "transfer" &&
                args[0] === signer &&
                args[1] === payee &&
                args[2] === BigInt(amount),
        );
        if (agreed < 0 || invocation.subInvocations.length > 0) {
            return `${name} was not agreed`;
        }
        open.splice(agreed, 1);
    }
    return null;
}

/** The answer to a request: the positions to sign, and the first objection. */
export function check(request) {
    const sign = [];
    const objections = [];
    for (const [position, base64] of request.entries.entries()) {
        const found = objection(
            xdr.SorobanAuthorizationEntry.fromXDR(base64, "base64"),
            request,
        );
        if (found !== null) objections.push(found);
        // The user agreed to one call. A second signature for it would pay for it a second time.
        else if (sign.length > 0)
            objections.push("the agreed call is already signed");
        else sign.push(position);
    }
    return { sign, reason: objections[0] ?? "" };
}
