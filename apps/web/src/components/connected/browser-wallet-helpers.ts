import { compressedBrowserPublicKey } from "@/api/native-wallets";
import {
  getWalletBrowserKey,
  signWalletBody,
  WalletBrowserKeyError,
  type WalletBrowserKeyScope,
} from "@/lib/wallet-browser-key";

export function browserWalletScope(
  userId: string,
  organizationId: string,
  enrollmentId: string,
): WalletBrowserKeyScope {
  return {
    origin: window.location.origin,
    userId,
    organizationId,
    enrollmentId,
  };
}

export async function downloadWalletBackup(
  enrollmentId: string,
  encrypted: string,
) {
  const filename = `azums-wallet-${enrollmentId}.encrypted.json`;
  const data = new Blob([encrypted], { type: "application/json" });
  // A direct file save survives closing an automated or private browser session.
  // The picker and file contents stay entirely on the customer's device.
  const picker = (
    window as Window & {
      showSaveFilePicker?: (options: {
        suggestedName: string;
        types: Array<{ description: string; accept: Record<string, string[]> }>;
      }) => Promise<{
        createWritable(): Promise<{
          write(data: Blob): Promise<void>;
          close(): Promise<void>;
        }>;
      }>;
    }
  ).showSaveFilePicker;
  if (picker) {
    const handle = await picker.call(window, {
      suggestedName: filename,
      types: [
        {
          description: "Encrypted Azums wallet backup",
          accept: { "application/json": [".json"] },
        },
      ],
    });
    const file = await handle.createWritable();
    await file.write(data);
    await file.close();
    return;
  }
  const url = URL.createObjectURL(data);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function signBrowserWalletRequest(
  scope: WalletBrowserKeyScope,
  original: string,
  expectedPublic: string,
  expectedCredential: string,
) {
  const key = await getWalletBrowserKey(scope);
  if (
    !key ||
    key.public_key !== expectedPublic ||
    compressedBrowserPublicKey(key.public_key) !== expectedCredential
  )
    throw new WalletBrowserKeyError(
      "key_missing",
      "Restore the original wallet key in this browser before approving this request.",
    );
  return signWalletBody(scope, original);
}
