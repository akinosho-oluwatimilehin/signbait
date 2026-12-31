// A careful signer in JavaScript. It signs an entry only if every call in it was agreed.
import { realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { text } from "node:stream/consumers";
import { check, creation } from "./signing-rules.mjs";

export { check, creation };

if (
    process.argv[1] &&
    realpathSync(process.argv[1]) ===
        realpathSync(fileURLToPath(import.meta.url))
) {
    console.log(JSON.stringify(check(JSON.parse(await text(process.stdin)))));
}
