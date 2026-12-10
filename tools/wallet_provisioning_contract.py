"""Wire contract for staged wallet provisioning batches and holder proof."""

ROOT = "/v1/organizations/{org}/wallet-provisioning"
UUID = {"type": "string", "format": "uuid"}
REF = {"type": "string", "pattern": "^[A-Za-z0-9_-]{2,80}$"}
PUBLIC_KEY = {"type": "string", "pattern": "^04[0-9a-f]{128}$"}
OWNERSHIP = {"type": "string", "enum": ["business_owned", "customer_owned"]}


def obj(properties):
    return {
        "type": "object",
        "properties": properties,
        "required": list(properties),
        "additionalProperties": False,
    }


JOB = obj({
    "id": UUID,
    "batch_id": UUID,
    "customer_reference": REF,
    "ownership_kind": OWNERSHIP,
    "state": {"type": "string", "enum": [
        "awaiting_credential", "queued", "unknown_outcome", "connected",
        "quarantined", "expired",
    ]},
    "original_body": {
        "type": ["string", "null"],
        "description": "Sign these exact UTF-8 bytes with the holder's P-256 key.",
    },
    "credential_expires_epoch": {"type": "integer"},
    "expires_epoch": {"type": "integer"},
    "holder_key_proven": {"type": "boolean"},
    "accounts": {"type": "array", "maxItems": 2, "items": obj({
        "id": UUID,
        "network": {"type": "string", "enum": ["base_sepolia", "solana_devnet"]},
        "address": {"type": "string"},
        "last_observed_at": {"type": ["string", "null"], "format": "date-time"},
    })},
    "testnet": {"const": True},
})
BATCH = obj({
    "id": UUID, "organization_id": UUID,
    "items": {"type": "array", "minItems": 1, "maxItems": 100, "items": JOB},
    "testnet": {"const": True},
})
CREATE = obj({"items": {"type": "array", "minItems": 1, "maxItems": 100, "items": obj({
    "customer_reference": REF, "ownership_kind": OWNERSHIP, "public_key": PUBLIC_KEY,
})}})
PROOF = obj({
    "public_key": PUBLIC_KEY,
    "signature": {"type": "string", "pattern": "^[A-Za-z0-9_-]{86}$"},
})


def paths():
    routes = {}
    for suffix, method, summary, schema, request in [
        ("/batches", "post", "Admit a wallet provisioning batch", BATCH, CREATE),
        ("/batches/{batch}", "get", "Read the original wallet provisioning batch", BATCH, None),
        ("/jobs/{job}", "get", "Read a wallet provisioning job and verified accounts", JOB, None),
        ("/jobs/{job}/credential", "post", "Prove control of the wallet holder key", JOB, PROOF),
    ]:
        path = ROOT + suffix
        parameters = [
            {"name": name, "in": "path", "required": True, "schema": UUID}
            for name in ("org", "batch", "job") if "{" + name + "}" in path
        ]
        if request is CREATE:
            parameters.append({
                "name": "Idempotency-Key", "in": "header", "required": True,
                "schema": {"type": "string", "pattern": "^[A-Za-z0-9_-]{8,80}$"},
            })
        response_schema = {
            **schema,
            "properties": {**schema["properties"], "request_id": UUID},
        }
        operation = {
            "operationId": method + "_" + path.strip("/").replace("/", "_").replace("{", "").replace("}", "").replace("-", "_"),
            "summary": summary,
            "description": "Requires enabled staging testnet provisioning. Only a public holder key and a purpose-bound proof are accepted.",
            "security": [{"BearerAuth": []}, {"BrowserSession": []}],
            "x-permissions": ["organization:read", "wallets:read"] + (["wallets:write"] if request else []),
            "parameters": parameters,
            "responses": {
                "200": {"description": "Authoritative job state", "content": {"application/json": {"schema": response_schema}}},
                "400": {"description": "Invalid fields or holder proof"},
                "401": {"description": "Authentication required"},
                "402": {"description": "Current subscription does not allow new work"},
                "403": {"description": "Permission or provisioning allowance unavailable"},
                "404": {"description": "Wallet provisioning job or batch unavailable"},
                "409": {"description": "Original intent conflict, expiry, or wallet allowance reached"},
                "429": {"description": "Provider budget or rate limit reached"},
                "503": {"description": "Persistence or configuration unavailable"},
            },
        }
        if request:
            operation["requestBody"] = {
                "required": True, "content": {"application/json": {"schema": request}},
            }
        routes[path] = {method: operation}
    return routes
