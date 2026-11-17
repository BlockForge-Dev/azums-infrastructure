import type { Operations, OperationName } from './generated.js';
export type { Operations, OperationName, Models } from './generated.js';
export declare class AzumsError extends Error {
    readonly status: number;
    readonly code: string;
    readonly requestId: string | null;
    constructor(status: number, code: string, requestId: string | null);
}
export declare class AzumsTransportError extends Error {
    readonly outcomeMayBeUnknown: boolean;
    readonly operation: string;
    constructor(outcomeMayBeUnknown: boolean, operation: string);
}
export interface ClientOptions {
    baseUrl: string;
    organizationId: string;
    apiKey: string;
    timeoutMs?: number;
    fetch?: typeof fetch;
}
export declare class AzumsClient {
    #private;
    constructor(options: ClientOptions);
    toJSON(): {
        organizationId: string;
        baseUrl: string;
        apiKey: string;
        namespace: string;
    };
    request<K extends OperationName>(operation: K, input: Operations[K]['input']): Promise<Operations[K]['output']>;
}
