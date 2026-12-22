# Changes

## Unreleased

- Added command builders, user and message menus, explicit global registration and interaction reply helpers.
- Added scoped one-shot Gateway collectors, bounded resource caching and channel history pagination.
- Added a read-only connectivity check and a private ticket preview example with an expiring button.
- Added fluent Components V2 options, thumbnail sizes, file filters, submission helpers, display-only website previews and two interactive setup demos.
- Upgraded syn and ed25519-dalek to v3. Symphonia 0.6 is available through the media feature. Voice retains the codecs required by Songbird 0.6.
- Normal CI uses job summaries. Artifact uploads are opt-in for manual runs.

## 0.3.0

- Added optional Songbird voice integration, Redis cache, shared HTTP budget, signed HTTP interactions, and OAuth code flow helpers.
- Added command and event attribute macros, six examples, a benchmark chart, a feature guide and GitHub Actions checks.
- Reduced allocations in route creation, component assembly, typed REST decoding, command routing and multipart retries.
- Added per-resource bucket tracking and global 429 pauses. The Gateway can skip unhandled dispatch bodies while retaining resume sequence numbers.

## 0.1.0

- Initial generated Discord routes, models, Gateway, command router and Components V2.
