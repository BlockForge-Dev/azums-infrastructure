/** Server-side verification only. Persistently deduplicate the verified event ID
 * in the same business transaction as its effect. Verification is not dedupe. */
export async function verifyWebhook(input) {
    try {
        const { secret, eventId, timestamp, signature, body } = input;
        if (!/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(eventId)
            || !/^(0|[1-9][0-9]*)$/.test(timestamp) || body.length > 65536)
            return false;
        const seconds = Number(timestamp), now = input.now ?? Math.floor(Date.now() / 1000);
        if (!Number.isSafeInteger(seconds) || !Number.isSafeInteger(now) || Math.abs(now - seconds) > 300)
            return false;
        const decode = (value) => {
            if (!/^[A-Za-z0-9+/]{43}=$/.test(value))
                throw Error("Invalid encoding");
            const binary = atob(value);
            if (btoa(binary) !== value)
                throw Error("Noncanonical encoding");
            return Uint8Array.from(binary, (c) => c.charCodeAt(0));
        };
        if (!secret.startsWith("whsec_") || !signature.startsWith("v1,"))
            return false;
        const key = await crypto.subtle.importKey("raw", decode(secret.slice(6)), { name: "HMAC", hash: "SHA-256" }, false, ["verify"]);
        const prefix = new TextEncoder().encode(`${eventId}.${timestamp}.`), data = new Uint8Array(prefix.length + body.length);
        data.set(prefix);
        data.set(body, prefix.length);
        return await crypto.subtle.verify("HMAC", key, decode(signature.slice(3)), data);
    }
    catch {
        return false;
    }
}
