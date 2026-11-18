# Original Lovable presentation restoration

The design authority is `azums-source.zip`, explicitly confirmed by the founder. The two November 17 starter/handoff ZIPs contain the older interface supplied to Lovable and are not the target design.

The previous integration approximated Lovable components. This change restores its workspace shell markup, Button wrappers, organization switcher, account panel, navigation and original pure presentation functions. A small typed route adapter preserves Azums's existing `/app` routes. Session identity, tenant switching, wallet reads, permissions and sign-out still use the existing connected backend client. Theme state now updates the document root as the export expects, preserving the ambient background. Unknown metric values retain the original card geometry with a neutral availability indicator; empty wallet shortcuts remain compact.

The exact Geist font was already correct. Earlier investigation suspected a global form typography override; current source inspection did not confirm such a rule. The verified differences were component markup, navigation/control styles, metric footer height, oversized wallet empty states and the background override. This correction addresses those observed differences.

## Validation

The untouched export was rendered privately on loopback alongside the connected implementation. Only that isolated layout check supplied synthetic empty-tenant API responses; no such interception, reference app or mock client is shipped. At 1440 x 1000, eighteen shared components match every recorded typography, geometry and spacing property, including 232 px sidebar, 64 px topbar, 27 px heading, 136 px metric cards and 210 px chart. Canvas measurements of Geist weights 400, 450, 500, 550, 600, 650 and 700 are identical. See [measured evidence](evidence/lovable-original-presentation/local-review.json).

The document height and content-dependent table/asset widths differ because actual records are empty rather than prototype sample data. The empty financial charts contain no invented series. Local desktop and 390 px mobile navigation, page search, theme switching and wallet permission gating pass; forty existing frontend tests pass. Type checking and production builds are required before release. Authenticated founder-session visual review on staging has not been performed by automation.

## Release boundaries

This is a frontend-only staging update. No Rust code, database migrations, provider policies, API contracts or financial execution controls are changed. Production and the unfinished recurring billing work in the primary worktree are excluded. A successful deployment must verify identical backend inputs and unchanged backend/database/production container identities, then fetch the actual staged JavaScript and font bytes and confirm unauthenticated wallet access remains denied.
