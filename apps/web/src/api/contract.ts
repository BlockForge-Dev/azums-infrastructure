import raw from "./contract.json";
import type { OperationId } from "./generated";

export type Schema = {
  $ref?: string;
  type?: string | string[];
  const?: unknown;
  enum?: unknown[];
  properties?: Record<string, Schema>;
  required?: string[];
  items?: Schema;
  allOf?: Schema[];
  anyOf?: Schema[];
  oneOf?: Schema[];
  additionalProperties?: boolean | Schema;
  pattern?: string;
  format?: string;
  minLength?: number;
  maxLength?: number;
  minimum?: number;
  maximum?: number;
  minItems?: number;
  maxItems?: number;
  description?: string;
  default?: unknown;
};
export type Parameter = {
  name: string;
  in: string;
  required?: boolean;
  schema: Schema;
};
export type Operation = {
  path: string;
  method: string;
  summary: string;
  description: string;
  parameters: Parameter[];
  request: Schema | null;
  responses: Record<string, Schema | null>;
  security: unknown[];
};
export const contract = raw as unknown as {
  sha256: string;
  schemas: Record<string, Schema>;
  operations: Record<OperationId, Operation>;
};
export function resolve(schema: Schema): Schema {
  return schema.$ref
    ? resolve(contract.schemas[schema.$ref.split("/").pop()!] ?? {})
    : schema;
}
export function validate(schema: Schema, value: unknown, at = "value"): void {
  schema = resolve(schema);
  if ("const" in schema && value !== schema.const)
    throw new Error(`${at}: unexpected constant`);
  if (schema.enum && !schema.enum.includes(value))
    throw new Error(`${at}: unsupported value`);
  if (schema.allOf) schema.allOf.forEach((s) => validate(s, value, at));
  for (const choices of [schema.anyOf, schema.oneOf]) {
    if (choices) {
      const matches = choices.filter((s) => {
        try {
          validate(s, value, at);
          return true;
        } catch {
          return false;
        }
      }).length;
      if (!matches || (choices === schema.oneOf && matches !== 1))
        throw new Error(`${at}: invalid variant`);
    }
  }
  const types = Array.isArray(schema.type)
    ? schema.type
    : schema.type
      ? [schema.type]
      : [];
  const kind =
    value === null ? "null" : Array.isArray(value) ? "array" : typeof value;
  if (
    types.length &&
    !types.some(
      (t) =>
        t === kind ||
        (t === "integer" &&
          typeof value === "number" &&
          Number.isSafeInteger(value)),
    )
  )
    throw new Error(`${at}: invalid type`);
  if (typeof value === "string") {
    if (
      (schema.minLength !== undefined && value.length < schema.minLength) ||
      (schema.maxLength !== undefined && value.length > schema.maxLength) ||
      (schema.pattern && !new RegExp(schema.pattern).test(value))
    )
      throw new Error(`${at}: invalid format`);
    if (
      schema.format === "uuid" &&
      !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(
        value,
      )
    )
      throw new Error(`${at}: invalid identifier`);
  }
  if (
    typeof value === "number" &&
    (!Number.isFinite(value) ||
      (schema.minimum !== undefined && value < schema.minimum) ||
      (schema.maximum !== undefined && value > schema.maximum))
  )
    throw new Error(`${at}: out of range`);
  if (Array.isArray(value)) {
    if (
      (schema.minItems !== undefined && value.length < schema.minItems) ||
      (schema.maxItems !== undefined && value.length > schema.maxItems)
    )
      throw new Error(`${at}: invalid item count`);
    value.forEach((v, i) => validate(schema.items ?? {}, v, `${at}[${i}]`));
  } else if (value !== null && typeof value === "object") {
    const obj = value as Record<string, unknown>;
    for (const k of schema.required ?? [])
      if (!(k in obj)) throw new Error(`${at}.${k}: required`);
    for (const [k, v] of Object.entries(obj)) {
      const field = schema.properties?.[k];
      if (field) validate(field, v, `${at}.${k}`);
      else if (schema.additionalProperties === false)
        throw new Error(`${at}: unknown field`);
      else if (
        schema.additionalProperties &&
        typeof schema.additionalProperties === "object"
      )
        validate(schema.additionalProperties, v, `${at}.${k}`);
    }
  }
}
