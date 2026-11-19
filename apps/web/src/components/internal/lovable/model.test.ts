import { expect, it } from "vitest";
import { formatAmount, compareAmount } from "./data";
import { applyTableQuery, toCsv } from "./table-view";
it("keeps original minor units exact beyond JavaScript's safe integer and never gives an unknown amount a fake zero", () => {
  expect(formatAmount("9007199254740993", "NGN")).toBe(
    "NGN 90,071,992,547,409.93",
  );
  expect(formatAmount("—", "NGN")).toBe("—");
});
it("sorts genuine amounts numerically within their original currency without floating point conversion", () => {
  const rows = [
    { amount: "100", currency: "NGN" },
    { amount: "9", currency: "NGN" },
    { amount: "9007199254740993", currency: "NGN" },
    { amount: "9007199254740992", currency: "NGN" },
  ];
  const result = applyTableQuery(
    rows,
    [{ key: "amount", get: (r) => r.amount, compare: compareAmount }],
    {
      q: "",
      filters: {},
      sortKey: "amount",
      sortDir: "asc",
      page: 1,
      pageSize: 10,
    },
    {},
  );
  expect(result.rows.map((r) => r.amount)).toEqual([
    "9",
    "100",
    "9007199254740992",
    "9007199254740993",
  ]);
});
it("escapes spreadsheet formulas and embedded separators without changing integer amount strings", () => {
  const csv = toCsv(
    ["Name", "Amount minor"],
    [
      ["=HYPERLINK(unsafe)", "9007199254740993"],
      ["Line\rbreak,quoted", "9"],
    ],
  );
  expect(csv).toContain("'=HYPERLINK(unsafe),9007199254740993");
  expect(csv).toContain('"Line\rbreak,quoted",9');
});
