import { afterEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { createRequire } from "node:module";
import QRCode from "qrcode";
import jsQR from "jsqr";
import { authenticatorUri, RecoveryCodes, SecretControls } from "./mfa-secrets";

const secret = "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP";
const uri = `otpauth://totp/Azums:qa%40example.test?secret=${secret}&issuer=Azums&algorithm=SHA1&digits=6&period=30`;
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("encodes a locally generated QR that independently decodes to the exact server-issued TOTP URI", async () => {
  const url = await QRCode.toDataURL(authenticatorUri(uri, secret), {
    width: 256,
    margin: 4,
    errorCorrectionLevel: "M",
  });
  const png = createRequire(__filename)("pngjs") as {
    PNG: {
      sync: {
        read: (data: Buffer) => {
          width: number;
          height: number;
          data: Uint8Array;
        };
      };
    };
  };
  const pixels = png.PNG.sync.read(Buffer.from(url.split(",")[1]!, "base64"));
  const decoded = jsQR(
    new Uint8ClampedArray(pixels.data),
    pixels.width,
    pixels.height,
  );
  expect(decoded?.data).toBe(new URL(uri).toString());
  expect(() =>
    authenticatorUri(uri.replace("issuer=Azums", "issuer=Other"), secret),
  ).toThrow();
  expect(() => authenticatorUri(uri + `&secret=${secret}`, secret)).toThrow();
  expect(() =>
    authenticatorUri(uri.replace("otpauth:", "https:"), secret),
  ).toThrow();
  expect(() =>
    authenticatorUri(uri, "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
  ).toThrow();
});

it("keeps the setup key out of displayed input until revealed and copies only on user action", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });
  render(
    <SecretControls
      value={secret}
      label="Authenticator setup key"
      filename="test.txt"
      description="Private"
      downloadContents={secret}
    />,
  );
  expect(screen.getByLabelText("Authenticator setup key")).toHaveValue("");
  expect(writeText).not.toHaveBeenCalled();
  fireEvent.click(
    screen.getByRole("button", { name: "Show authenticator setup key" }),
  );
  expect(screen.getByLabelText("Authenticator setup key")).toHaveValue(secret);
  fireEvent.click(
    screen.getByRole("button", { name: "Hide authenticator setup key" }),
  );
  expect(screen.getByLabelText("Authenticator setup key")).toHaveValue("");
  fireEvent.click(screen.getByRole("button", { name: "Copy key" }));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(secret));
  expect(await screen.findByRole("status")).toHaveTextContent("copied");
});

it("does not claim a denied clipboard write succeeded", async () => {
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText: vi.fn().mockRejectedValue(new Error("denied")) },
  });
  render(
    <SecretControls
      value={secret}
      label="Authenticator setup key"
      filename="test.txt"
      description="Private"
      downloadContents={secret}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Copy key" }));
  expect(await screen.findByRole("status")).toHaveTextContent(
    "Copy is unavailable",
  );
});

it("downloads the actual once-issued recovery codes and requires explicit acknowledgement", async () => {
  const codes = ["111111111111111111111111", "222222222222222222222222"];
  const saved = vi.fn();
  let blob: Blob | undefined;
  Object.defineProperty(URL, "createObjectURL", {
    configurable: true,
    value: vi.fn((value: Blob) => {
      blob = value;
      return "blob:local-recovery-test";
    }),
  });
  Object.defineProperty(URL, "revokeObjectURL", {
    configurable: true,
    value: vi.fn(),
  });
  const click = vi
    .spyOn(HTMLAnchorElement.prototype, "click")
    .mockImplementation(() => {});
  render(
    <RecoveryCodes codes={codes} email="qa@example.test" onSaved={saved} />,
  );
  expect(screen.getByLabelText("Recovery codes")).toHaveValue("");
  expect(saved).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Download codes" }));
  expect(click).toHaveBeenCalledOnce();
  const contents = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = reject;
    reader.readAsText(blob!);
  });
  expect(contents).toContain(codes.join("\n"));
  expect(contents).toContain(
    "Each code can be used once after password sign-in",
  );
  fireEvent.click(
    screen.getByRole("button", { name: "I have saved my recovery codes" }),
  );
  expect(saved).toHaveBeenCalledOnce();
});
