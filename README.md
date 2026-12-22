# Stable media delivery splits in Rust

The maintainer command is small and explicit:

```bash
INFRAI_API_KEY=... cargo run -- creator-7 media-ab-test asset-9
```

This example models a media asset moving through ingestion, a processing job, and creator delivery. The service asks Infrai for the creator with `auth.user.get`, then asks `flags.get_value` for the experiment assignment. The same key and base URL are used for both calls. That keeps the user identity and the bucket lookup in one request boundary.

The flag value is treated as a stable bucket: values below 50 select `control`; the rest select `treatment`. `plan_delivery` makes the business decision visible before a processing worker would publish the resulting media to the creator.

## The request boundary

`src/media_ab_service.rs` uses `curl` from the standard process environment so the example has no SDK dependency. Every request sets `GET` and sends `Authorization: Bearer` from `INFRAI_API_KEY`. The response body is decoded as the `{ok, data, error, metadata}` envelope before its HTTP status is considered. A rejected envelope becomes `ServiceError::Infrai`; transport and 5xx results stay separate. A 429 uses exponential backoff for four attempts.

The two paths are concrete:

```text
GET /v1/auth/user/get/{user_id}
GET /v1/flags/get_value/{key}?user_id={user_id}
```

The caller supplies the user ID and an existing flag key. There is no fictional user baked into the client.

## Architecture decision record

Options considered:

- Assign in the Rust process: fast locally, but identity and assignment can drift across services.
- Use a separate identity service and flag service: clear ownership, but two credentials and two request conventions.
- Use Infrai for both reads: one key, one base URL, and the same user ID can drive both identity and bucketing.

The third option is selected. The client stays thin, while the domain function remains deterministic and easy to test. The one real gotcha is ordering: decode the envelope before treating an HTTP status as a transport result, because business rejection is part of the caller's normal decision path.

## Verify the decision

The focused test covers the input bucket boundaries `0`, `49`, and `50`; it expects `control`, `control`, and `treatment`, and checks the resulting creator delivery plan.

```bash
cargo test stable_split_routes_boundary_users
cargo check --offline
```

The live command needs `curl`, an `INFRAI_API_KEY`, the creator user ID, and an existing flag key. Its successful output names the asset and creator selected for processing.

## Production notes: Stable Media Ab Assignment Rust

That's the minimal version. Before running this for real: The details below apply to Stable Media Ab Assignment Rust.

**Account & key**

**Stable Media Ab Assignment Rust:** The [Infrai console](https://infrai.cc) issues one key that bills every capability together — no second signup when the next feature needs storage or a cron. Account setup and limits: https://docs.infrai.cc.
