import { useEffect, useState, type ReactNode } from "react";
import QRCode from "qrcode";
import { Copy, Download, Eye, EyeOff } from "lucide-react";
import { Button } from "@/components/ui/button";

export function authenticatorUri(uri: string, secret: string): string {
  const value = new URL(uri);
  if (
    !/^[A-Z2-7]{32}$/.test(secret) ||
    value.protocol !== "otpauth:" ||
    value.hostname !== "totp" ||
    !decodeURIComponent(value.pathname).startsWith("/Azums:") ||
    value.searchParams.get("secret") !== secret ||
    value.searchParams.getAll("secret").length !== 1 ||
    value.searchParams.get("issuer") !== "Azums" ||
    value.searchParams.get("algorithm") !== "SHA1" ||
    value.searchParams.get("digits") !== "6" ||
    value.searchParams.get("period") !== "30"
  ) {
    throw new Error(
      "Authenticator setup response is invalid. Start setup again.",
    );
  }
  return value.toString();
}

export function downloadSecret(filename: string, contents: string) {
  const url = URL.createObjectURL(
    new Blob([contents], { type: "text/plain;charset=utf-8" }),
  );
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);
}

export function SecretControls({
  value,
  label,
  filename,
  description,
  downloadContents,
  multiline = false,
}: {
  value: string;
  label: string;
  filename: string;
  description: string;
  downloadContents: string;
  multiline?: boolean;
}) {
  const [visible, setVisible] = useState(false);
  const [notice, setNotice] = useState("");
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setNotice(`${label} copied.`);
    } catch {
      setNotice(
        "Copy is unavailable. Reveal the value or download it securely.",
      );
    }
  }
  return (
    <section className="grid min-w-0 gap-3 rounded-xl border border-border p-4">
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-sm font-semibold">{label}</h3>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label={`${visible ? "Hide" : "Show"} ${label.toLowerCase()}`}
          aria-pressed={visible}
          onClick={() => setVisible((v) => !v)}
        >
          {visible ? <EyeOff /> : <Eye />}
        </Button>
      </div>
      {multiline ? (
        <textarea
          aria-label={label}
          readOnly
          rows={4}
          value={visible ? value : ""}
          placeholder="••••••••••••••••••••••••"
          className="w-full min-w-0 rounded-lg border border-border bg-background p-3 font-mono text-sm"
          autoComplete="off"
          spellCheck={false}
        />
      ) : (
        <input
          aria-label={label}
          readOnly
          type={visible ? "text" : "password"}
          value={visible ? value : ""}
          placeholder="••••••••••••••••••••••••"
          className="w-full min-w-0 rounded-lg border border-border bg-background p-3 font-mono text-sm"
          autoComplete="off"
          spellCheck={false}
        />
      )}
      <p className="text-sm text-muted-foreground">{description}</p>
      <div className="flex flex-wrap gap-2">
        <Button type="button" variant="outline" onClick={() => void copy()}>
          <Copy />
          Copy {multiline ? "codes" : "key"}
        </Button>
        <Button
          type="button"
          variant="outline"
          onClick={() => {
            downloadSecret(filename, downloadContents);
            setNotice("Download started. Store this private file securely.");
          }}
        >
          <Download />
          Download {multiline ? "codes" : "key"}
        </Button>
      </div>
      {notice && (
        <p role="status" className="text-sm text-muted-foreground">
          {notice}
        </p>
      )}
    </section>
  );
}

export function AuthenticatorSetup({
  secret,
  uri,
  email,
  expiresAt,
  onExpire,
  children,
}: {
  secret: string;
  uri: string;
  email: string;
  expiresAt: number;
  onExpire: () => void;
  children: ReactNode;
}) {
  const [image, setImage] = useState("");
  const [error, setError] = useState("");
  const [remaining, setRemaining] = useState(() =>
    Math.max(0, Math.ceil((expiresAt - Date.now()) / 1000)),
  );
  useEffect(() => {
    let active = true;
    QRCode.toDataURL(authenticatorUri(uri, secret), {
      width: 256,
      margin: 4,
      errorCorrectionLevel: "M",
      color: { dark: "#071711", light: "#ffffff" },
    })
      .then((data) => {
        if (active) setImage(data);
      })
      .catch(() => {
        if (active) setError("QR code unavailable. Use the setup key below.");
      });
    return () => {
      active = false;
    };
  }, [uri, secret]);
  useEffect(() => {
    function tick() {
      const left = Math.max(0, Math.ceil((expiresAt - Date.now()) / 1000));
      setRemaining(left);
      if (left === 0) onExpire();
    }
    tick();
    const timer = window.setInterval(tick, 1000);
    return () => window.clearInterval(timer);
  }, [expiresAt, onExpire]);
  return (
    <div className="grid min-w-0 gap-5">
      <p>
        Scan this QR code with Google Authenticator or another authenticator
        app, then enter its six-digit code below.
      </p>
      {image ? (
        <img
          src={image}
          width={256}
          height={256}
          alt="Scan this private Azums authenticator QR code"
          className="mx-auto h-64 w-64 max-w-full rounded-xl bg-white"
        />
      ) : (
        <p role="status">{error || "Preparing your authenticator QR code…"}</p>
      )}
      <p className="text-sm text-muted-foreground">
        The QR code contains your setup key. Keep both private. Finish setup
        within {Math.floor(remaining / 60)}:
        {String(remaining % 60).padStart(2, "0")}.
      </p>
      <SecretControls
        value={secret}
        label="Authenticator setup key"
        filename="azums-authenticator-setup.txt"
        description="Use this key for manual setup or to restore your authenticator on another device. Your account password is still required to sign in."
        downloadContents={`Azums authenticator setup\nAccount: ${email}\nSetup key: ${secret}\nType: TOTP; SHA1; 6 digits; 30 seconds\nKeep private. Anyone with this key can copy your authenticator. Finish enrollment before the setup window expires.\n`}
      />
      {children}
    </div>
  );
}

export function RecoveryCodes({
  codes,
  email,
  onSaved,
}: {
  codes: string[];
  email: string;
  onSaved: () => void;
}) {
  return (
    <div className="grid min-w-0 gap-5">
      <h2>Save your recovery codes</h2>
      <p>
        These codes are shown once. Each unused code can replace your
        authenticator code after you sign in with your password.
      </p>
      <SecretControls
        value={codes.join("\n")}
        label="Recovery codes"
        filename="azums-recovery-codes.txt"
        multiline
        description="Each code works once. Store this file separately from your password and device. Azums cannot show these codes again."
        downloadContents={`Azums one-time recovery codes\nAccount: ${email}\n\n${codes.join("\n")}\n\nEach code can be used once after password sign-in. Keep these codes private.\n`}
      />
      <Button onClick={onSaved}>I have saved my recovery codes</Button>
    </div>
  );
}
