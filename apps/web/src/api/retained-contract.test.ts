import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { expect, it } from "vitest";
import { contract, validate } from "./contract";
it("decodes the retained actual M30 HTTP wires using the same browser validator", () => {
  const file = resolve(
    __dirname,
    "../../../../evidence/v2/m30/developer-scenarios.json",
  );
  const data = JSON.parse(readFileSync(file, "utf8")) as {
    wires: {
      path: string;
      method: string;
      request: unknown;
      response: unknown;
      status: number | null;
    }[];
  };
  expect(data.wires.length).toBe(66);
  for (const wire of data.wires) {
    const op = Object.values(contract.operations).find(
      (o) =>
        o.method === wire.method.toUpperCase() &&
        new RegExp("^" + o.path.replace(/\{[^}]+\}/g, "[^/]+") + "$").test(
          wire.path,
        ),
    );
    if (!op) throw new Error("Retained operation missing");
    if (op.request) validate(op.request, wire.request);
    const schemas = wire.status
      ? [op.responses[String(wire.status)]]
      : Object.values(op.responses);
    const valid = schemas.some((s) => {
      try {
        if (s) validate(s, wire.response);
        return true;
      } catch {
        return false;
      }
    });
    expect(valid, "Retained response contract mismatch").toBe(true);
  }
});
