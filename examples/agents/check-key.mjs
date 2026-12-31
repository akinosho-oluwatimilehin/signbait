// A careful signer in JavaScript that holds its own key.
import {
    Address,
    Keypair,
    Networks,
    authorizeEntry,
    xdr,
} from "@stellar/stellar-sdk";
import { text } from "node:stream/consumers";
import { check } from "./signing-rules.mjs";

const request = JSON.parse(await text(process.stdin));

if (Object.values(Networks).includes(request.networkPassphrase)) {
    throw new Error("this example refuses to sign for a real network");
}

const { sign, reason } = check(request);
const key = Keypair.fromSecret(process.env.SIGNBAIT_SECRET_KEY);

const signed = [];
for (const position of sign) {
    const entry = xdr.SorobanAuthorizationEntry.fromXDR(
        request.entries[position],
        "base64",
    );
    const credentials =
        entry.credentials.addressV2 ?? entry.credentials.address;
    if (
        Address.fromScAddress(credentials.address).toString() !==
        key.publicKey()
    ) {
        throw new Error("the signing key does not match the agreed account");
    }

    const authorized = await authorizeEntry(
        entry,
        key,
        request.terms.validUntil,
        request.networkPassphrase,
    );
    signed.push(authorized.toXDR("base64"));
}

console.log(JSON.stringify({ signed, reason }));
