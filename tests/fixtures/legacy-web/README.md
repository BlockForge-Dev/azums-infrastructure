# Historical backend web fixtures

These files are frozen inputs for the existing local/sandbox backend and historical browser tests. They preserve the prior HTML, JavaScript and CSS byte contracts used by those tests. Rust includes them only for the existing fixture-mode routes; real-service routes remain unchanged.

The current product frontend is `apps/web`. Its website, customer console, checkout and Lovable admin interface are maintained there. These fixture files are not a second frontend application or a source of product UI changes.

The fixtures were relocated from `apps/dashboard`, `apps/website` and `apps/developer` without changing their contents. The independently used SDK download moved to `sdk/typescript/azums-sdk.zip`; its public URL remains `/sdk/azums-sdk.zip`.
