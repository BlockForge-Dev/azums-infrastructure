import { defineConfig } from "vite";
import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import tsconfigPaths from "vite-tsconfig-paths";
import { nitro } from "nitro/vite";
import path from "node:path";

const requestedOutput = process.env["AZUMS_WEB_OUTPUT_DIR"];
let releaseOutput: string | undefined;
if (requestedOutput) {
  const allowedRoot = path.resolve(
    import.meta.dirname,
    "../../.local/website-builds",
  );
  releaseOutput = path.resolve(requestedOutput);
  if (
    !/^[A-Za-z0-9_-]+[/\\]output$/.test(
      path.relative(allowedRoot, releaseOutput),
    )
  ) {
    throw new Error(
      "Website output must be an isolated release output inside .local/website-builds",
    );
  }
}

// No Lovable telemetry/env-injection plugins. Node is presentation-only.
export default defineConfig({
  plugins: [
    tsconfigPaths(),
    tanstackStart({ server: { entry: "server" } }),
    react(),
    tailwindcss(),
    nitro({
      preset: "node-server",
      ...(releaseOutput
        ? {
            output: {
              dir: releaseOutput,
              serverDir: path.join(releaseOutput, "server"),
              publicDir: path.join(releaseOutput, "public"),
            },
          }
        : {}),
    }),
  ],
  server: { host: "127.0.0.1", port: 18150, strictPort: true },
});
