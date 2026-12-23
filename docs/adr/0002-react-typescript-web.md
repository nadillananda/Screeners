# 0002. React and TypeScript for the web client

Status: Accepted, 2026-12-23

## Context

The client is one dense, fast-updating table plus a few panels. It needs
virtualization, good keyboard support and a large pool of contributors.

## Options

| Option | Good | Bad |
|---|---|---|
| React + Vite | Largest ecosystem, TanStack Table and Virtual, most contributors know it | Easy to over-render if state is not sliced well |
| SvelteKit | Less code, fine-grained updates | Smaller ecosystem for headless data grids |
| SolidJS | Fine-grained updates, very fast | Smaller contributor pool |
| Off-the-shelf grid (AG Grid) | Feature rich | Heavy, licensing tiers, hard to restyle |

## Decision

React with TypeScript in strict mode, built with Vite. TanStack Table for
table logic, TanStack Virtual for rows, Zustand for state. The WebSocket and
MessagePack decoding run in a Web Worker.

## Consequences

- We must be careful that a price tick re-renders one row, not the page.
  Cells subscribe to the smallest slice they need.
- No UI kit. We own the markup and styles, which keeps the bundle small.
