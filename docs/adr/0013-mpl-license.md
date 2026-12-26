# 0013. License the project under MPL-2.0

Status: Accepted, 2026-12-26. Replaces the license note at the end of 0010.

## Context

Screeners started under the MIT license. The passkey crates (webauthn-rs)
are MPL-2.0, so 0010 allowed that license for those crates only and kept
our own code MIT. The owner has since chosen MPL-2.0 for the whole project.

## Decision

- Everything in this repository is licensed under MPL-2.0 from this change
  on. The full text is in `LICENSE`.
- No per-file headers. MPL-2.0 lets the notice live in a `LICENSE` file
  where people would look for it, and the one at the top of the repository
  is that place.
- Contributions come in under the same license they go out under. This is
  stated in `CONTRIBUTING.md`.
- `cargo deny` now allows MPL-2.0 dependencies in general instead of naming
  each webauthn-rs crate.
- We do not add the "Incompatible With Secondary Licenses" notice, so the
  code can still be combined with GPL projects.

## Consequences

- Anyone can still use, change and ship Screeners, also inside closed
  products. What changes compared to MIT: if someone changes one of our
  files and shares the result, that file stays MPL-2.0 and its source has to
  be available. Their own new files can use any license.
- Copies people got before this change are still MIT. Only new versions are
  MPL-2.0.
- So far every change came from the owner or from Dependabot version bumps,
  so nobody else had to agree to the switch. Once outside contributors join,
  a future license change would need their consent.
