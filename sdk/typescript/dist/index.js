import { operations } from './operations.js';
export class AzumsError extends Error {
    status;
    code;
    requestId;
    constructor(status, code, requestId) {
        super(`Azums request rejected (${status}, ${code}); use the request ID with support.`);
        this.status = status;
        this.code = code;
        this.requestId = requestId;
        this.name = 'AzumsError';
    }
}
export class AzumsTransportError extends Error {
    outcomeMayBeUnknown;
    operation;
    constructor(outcomeMayBeUnknown, operation) {
        super(outcomeMayBeUnknown ? 'Request outcome may be unknown. Retain the original idempotency key and inspect the original resource before any retry.' : 'Read transport unavailable.');
        this.outcomeMayBeUnknown = outcomeMayBeUnknown;
        this.operation = operation;
        this.name = 'AzumsTransportError';
    }
}
function privateInput(value) {
    if (Array.isArray(value))
        return value.some(privateInput);
    if (value && typeof value === 'object')
        return Object.entries(value).some(([k, v]) => /^(private_?key|seed|mnemonic|password|recovery_codes|secret)$/i.test(k) || privateInput(v));
    return typeof value === 'number' && !Number.isSafeInteger(value);
}
export class AzumsClient {
    #key;
    #base;
    #org;
    #fetch;
    #timeout;
    constructor(options) {
        if (typeof document !== 'undefined')
            throw new TypeError('Use the Azums SDK on your server; never place API credentials in a browser.');
        const u = new URL(options.baseUrl);
        if (u.username || u.password || u.search || u.hash || u.pathname !== '/' || !(u.protocol === 'https:' || (u.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(u.hostname))))
            throw new TypeError('Use an HTTPS API origin, or a loopback HTTP origin for local fixtures.');
        if (!/^[a-f0-9-]{36}$/i.test(options.organizationId) || !/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/i.test(options.organizationId))
            throw new TypeError('Valid organization UUID required.');
        if (!/^azums_test_[a-f0-9]{64}$/.test(options.apiKey))
            throw new TypeError('A scoped sandbox API credential is required.');
        const timeout = options.timeoutMs ?? 15000;
        if (!Number.isSafeInteger(timeout) || timeout < 1 || timeout > 60000)
            throw new TypeError('Timeout must be 1-60000 milliseconds.');
        this.#key = options.apiKey;
        this.#org = options.organizationId;
        this.#base = u;
        this.#fetch = options.fetch ?? globalThis.fetch;
        this.#timeout = timeout;
    }
    toJSON() { return { organizationId: this.#org, baseUrl: this.#base.origin, apiKey: '[REDACTED]', namespace: 'sandbox' }; }
    async request(operation, input) {
        const op = operations[operation];
        if (!op)
            throw new TypeError('Known SDK operation required.');
        const args = input;
        if (op.idempotency && (!args.idempotencyKey || !/^[A-Za-z0-9_-]{8,80}$/.test(args.idempotencyKey)))
            throw new TypeError('An explicit stable Idempotency-Key of 8-80 characters is required.');
        if (privateInput(args.body))
            throw new TypeError('Private signing material, passwords and imprecise numbers are not SDK inputs.');
        const path = op.path.replace(/\{([^}]+)\}/g, (_, key) => { const value = key === 'org' ? this.#org : args.params?.[key]; if (typeof value !== 'string' || !value || value === '.' || value === '..' || /[\/?#%\u0000-\u0020]/.test(value))
            throw new TypeError('A safe path identifier is required.'); return encodeURIComponent(value); });
        const url = new URL(path, this.#base);
        if (url.origin !== this.#base.origin)
            throw new TypeError('Cross-origin SDK request rejected.');
        const headers = { 'Accept': 'application/json', 'Authorization': 'Bearer ' + this.#key };
        if (op.idempotency)
            headers['Idempotency-Key'] = args.idempotencyKey;
        let body;
        if (op.hasBody) {
            if (args.body === undefined)
                throw new TypeError('Request body required.');
            body = JSON.stringify(args.body);
            headers['Content-Type'] = 'application/json';
        }
        const controller = new AbortController(), timer = setTimeout(() => controller.abort(), this.#timeout);
        let response;
        let value;
        try {
            response = await this.#fetch(url, { method: op.method, headers, ...(body === undefined ? {} : { body }), signal: controller.signal, redirect: 'error', credentials: 'omit', cache: 'no-store' });
            value = await response.json();
        }
        catch {
            throw new AzumsTransportError(op.method !== 'GET', operation);
        }
        finally {
            clearTimeout(timer);
        }
        if (!response.ok) {
            const v = value;
            const code = typeof v?.code === 'string' && /^[a-z0-9_-]{1,64}$/.test(v.code) ? v.code : 'request_rejected';
            const raw = response.headers.get('x-request-id') ?? v?.request_id;
            const requestId = typeof raw === 'string' && /^[a-f0-9-]{36}$/i.test(raw) ? raw : null;
            throw new AzumsError(response.status, code, requestId);
        }
        return value;
    }
}
