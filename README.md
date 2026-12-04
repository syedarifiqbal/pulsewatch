# PulseWatch

Uptime and latency monitor built with [Laravel for Rust](https://laravel.com/rust) (Axum + Tokio), PostgreSQL and Inertia + React.

## Status

Phase 1 (in progress): hand-written application skeleton, auth guard and database schema
(users, workspaces, workspace_members, monitors, heartbeats, incidents, plus session, queue and workflow tables).
The frontend (Inertia + React + Tailwind) is not wired up yet.

## Design decisions

- Retry verification wait: 15 s. Incident reminder interval: 10 min. Public benchmark burst: 500 checks.
- Benchmark mode only ever targets endpoints owned by PulseWatch, never user-supplied URLs.
- Monitor URLs must be SSRF-safe: loopback, private and link-local addresses are rejected after DNS resolution.

## Run

```sh
cp .env.example .env   # then set APP_KEY and DATABASE_URL
cargo run -- migrate
cargo run
```

Requires Rust 1.99+ and PostgreSQL.
