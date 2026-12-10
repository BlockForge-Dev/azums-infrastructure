import { afterEach, expect, it, vi } from "vitest";
import { downloadWalletBackup } from "./browser-wallet-helpers";
afterEach(() => {
  Reflect.deleteProperty(window, "showSaveFilePicker");
  vi.restoreAllMocks();
});
it("saves only encrypted bytes to the customer-selected local file and waits for close", async () => {
  const write = vi.fn().mockResolvedValue(undefined),
    close = vi.fn().mockResolvedValue(undefined);
  const picker = vi
    .fn()
    .mockResolvedValue({ createWritable: async () => ({ write, close }) });
  Object.defineProperty(window, "showSaveFilePicker", {
    value: picker,
    configurable: true,
  });
  await downloadWalletBackup(
    "33333333-3333-4333-8333-333333333333",
    '{"ciphertext":"encrypted bytes"}',
  );
  expect(picker).toHaveBeenCalledWith(
    expect.objectContaining({
      suggestedName:
        "azums-wallet-33333333-3333-4333-8333-333333333333.encrypted.json",
    }),
  );
  expect(write).toHaveBeenCalledWith(expect.any(Blob));
  expect(close).toHaveBeenCalledTimes(1);
});
it("does not report a cancelled or failed backup save as successful", async () => {
  Object.defineProperty(window, "showSaveFilePicker", {
    value: vi
      .fn()
      .mockRejectedValue(new DOMException("Cancelled", "AbortError")),
    configurable: true,
  });
  await expect(
    downloadWalletBackup(
      "33333333-3333-4333-8333-333333333333",
      "encrypted bytes",
    ),
  ).rejects.toMatchObject({ name: "AbortError" });
  Object.defineProperty(window, "showSaveFilePicker", {
    value: vi.fn().mockResolvedValue({
      createWritable: async () => ({
        write: async () => {
          throw Error("disk unavailable");
        },
        close: vi.fn(),
      }),
    }),
    configurable: true,
  });
  await expect(
    downloadWalletBackup(
      "33333333-3333-4333-8333-333333333333",
      "encrypted bytes",
    ),
  ).rejects.toThrow("disk unavailable");
});
