---
title: Overview
description: "Origin is a reference architecture and starter system for modular desktop applications built with Rust and Tauri."
order: 0
---

Origin is not a framework that replaces Tauri, and not a monolithic crate every
application must depend on. It is a set of architecture rules, reusable platform crates,
security conventions and build processes, plus a reference application that demonstrates
all of it. The central rule: **domain code does not know Tauri exists.**

## Reading order and what is binding

Only two things are binding: [`ARCHITECTURE.md`](https://github.com/casoon/origin/blob/main/ARCHITECTURE.md)
(about 70 lines) and what `cargo xtask validate` enforces. Everything else is explanation
or background — read the [ADRs](https://github.com/casoon/origin/tree/main/adr) when you
want to know *why* a rule exists, not up front.

If you are new to Origin, read in this order:

1. [Installation](getting-started/installation/) and [Quickstart](getting-started/quickstart/) — get a project running.
2. [Architecture overview](concepts/overview/) — the layers and where code lives.
3. [The manifest](concepts/manifest/) and [Security](concepts/security/) — `app.toml` and security profiles.
4. [Creating a module](guides/creating-a-module/) — build your first feature area.

Everything else (auth, sync, AI/MCP, publishing, ADRs) can wait until your product needs it.

## Getting started

| Page | Purpose |
| --- | --- |
| [Installation](getting-started/installation/) | Prerequisites, a checkout, a scaffolded product, or single crates |
| [Quickstart](getting-started/quickstart/) | Run the demo, understand the layout |

## Concepts

| Page | Purpose |
| --- | --- |
| [Architecture overview](concepts/overview/) | Layers, crates, modules and the Tauri integration |
| [Architecture in the code](concepts/architecture/) | How the layers fit together and why |
| [Security](concepts/security/) | Permission model, capabilities, credential handling |
| [The manifest](concepts/manifest/) | app.toml, generated files, security profiles |

## Guides

| Page | Purpose |
| --- | --- |
| [Creating a module](guides/creating-a-module/) | Add a feature area to an application |
| [Authentication and connectors](guides/authentication/) | OAuth, accounts, connectors, rate limits |
| [Sync and jobs](guides/sync-and-jobs/) | Sync engine, policies, backoff, offline, jobs |
| [AI integration](guides/ai-integration/) | MCP as a driving adapter, the AI port, AI permissions |
| [Testing](guides/testing/) | Contract tests, test doubles, testing without a desktop |
| [Licensing](guides/licensing/) | License key, offline license document, trial, restricted mode |

## Project lifecycle

| Page | Purpose |
| --- | --- |
| [Updating a project](lifecycle/updating/) | `origin new`, migrations, keeping derivatives current |
| [Publishing](lifecycle/publishing/) | Publishing the `origin-*` crates and npm packages, in order |

## Reference

| Page | Purpose |
| --- | --- |
| [Crates and packages](reference/crates/) | Every published crate and package, with crates.io, docs.rs and npm links |

The architecture decisions behind all of this are recorded in
[adr/](https://github.com/casoon/origin/tree/main/adr).
