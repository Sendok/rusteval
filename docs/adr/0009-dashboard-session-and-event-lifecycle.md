# ADR-0009: dashboard session and event lifecycle

Status: accepted for C3 lifecycle hardening

## Context

C3's initial loopback dashboard used a one-use bootstrap token and CSRF-protected session but no server-side expiry, cancellation route, or replayable SSE. Run cancellation is already supported by the engine; the dashboard had not passed a cancellation token through. SSE was broadcast-only and reconnects could miss completion events.

## Decision

- Give each dashboard session an absolute eight-hour lifetime and align the HttpOnly cookie `Max-Age`. On expiry, clear server-side session and CSRF values and reject protected APIs. A new session requires restarting the local server for a fresh one-use bootstrap token.
- Keep run creation single-flight. Associate the active fixture run with an atomic cancellation flag, expose a same-origin/CSRF-protected `POST /api/v1/runs/cancel`, and pass that flag into the existing engine cancellation API. An interrupted run remains INCOMPLETE.
- Assign monotonic process-local SSE IDs, retain only the newest 128 event envelopes, and support bounded `Last-Event-ID` replay. If requested history has expired, send a `stream.reset` marker with the oldest/latest retained IDs. Cap concurrent SSE streams at eight and release the slot when a client disconnects or its session expires.
- Add an explicit dashboard cancel control while a run request is active. Browser EventSource reconnect behavior uses the standard `Last-Event-ID` header.

## Consequences and limits

Run cancellation is cooperative and does not guarantee interruption of already-running external requests; dashboard runs remain fixture-only. Session expiry is absolute, not idle/sliding. SSE IDs/history reset on server restart and replay is process-local, bounded, and best-effort. The cancel response confirms a request, not that the engine was stopped before completion. Durable run storage remains opt-in; default retention needs a separate privacy decision.
