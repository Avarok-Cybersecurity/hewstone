# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| default branch (`main`) | yes |
| latest 0.x minor | yes |
| anything else | no |

Security fixes ship in a patch release of the latest minor version.

## Reporting a vulnerability

Please report privately, not in a public issue: open a private security advisory at
<https://github.com/Avarok-Cybersecurity/hewstone/security/advisories/new>.

Include the version or commit and a small input that shows the problem, without secrets. Expect an
acknowledgement within a few days. Fixes are developed privately and disclosed with the patched
release, crediting the reporter unless you prefer otherwise.

## Threat model

hewstone reads configuration that may come from strangers. Nothing in it is trusted.

**In scope**, for any input:

- memory unsafety of any kind (none should be possible without `unsafe`);
- a trap, a hang, or time or memory out of proportion to the input;
- a result that leaves out or moves a part of the configuration without an error.

**Out of scope, and worth knowing:**

- **Nothing is evaluated.** Expressions come back as text. What a program does with that text is its
  own affair.
- **Secrets stay secrets.** A password in a configuration is a password in the JSON.
- **`convertFiles` reads the folder that it is given.** Its path is the caller's responsibility.
