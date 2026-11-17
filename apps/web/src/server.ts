import handler from "@tanstack/react-start/server-entry";
// No module-global captured errors or request telemetry.
export default {
  async fetch(request: Request) {
    try {
      return await handler.fetch(request);
    } catch {
      return new Response("This page is unavailable. Please refresh.", {
        status: 500,
        headers: {
          "Content-Type": "text/plain; charset=utf-8",
          "Cache-Control": "no-store",
        },
      });
    }
  },
};
