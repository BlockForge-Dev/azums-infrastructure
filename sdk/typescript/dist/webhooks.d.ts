/** Server-side verification only. Persistently deduplicate the verified event ID
 * in the same business transaction as its effect. Verification is not dedupe. */
export declare function verifyWebhook(input: {
    secret: string;
    eventId: string;
    timestamp: string;
    signature: string;
    body: Uint8Array;
    now?: number;
}): Promise<boolean>;
