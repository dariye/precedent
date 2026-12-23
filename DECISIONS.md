# Decisions

_Outcomes only. Each entry is rewritten to stay true; git and the named bead keep the history. Where anything else disagrees, this file wins. The layout is provisional until precedent-6vi.1 is settled._

## 1. Changing a decision: **rewritten in place**

Decided 2026-12-23. Reasoning: precedent-49l. A reader should find only what is true now, and a checker shouldn't wait for a "superseded" mark that never comes.
**Refused:** dated amendment chains, append-only entries.

## 2. Language: **Rust**

Decided 2026-12-23. Reasoning: precedent-ci5. One binary runs the same in any repo, in git hooks and in CI.
**Refused:** Rattle, which only targets x86-64 Linux.

## 3. Audience: **the user first, built to be shared**

Decided 2026-12-23. Reasoning: precedent-3j6. It has to work on the user's own repos before anyone else is asked to try it.

## 4. Scope: **all of it, one decision at a time**

Decided 2026-12-23. Reasoning: precedent-996. The whole plan in `docs/build-plan.md` gets built. The user settles each open decision in order, and the work runs through Paseo.

## 5. Name: **precedent, as a working name**

Decided 2026-12-23. Reasoning: precedent-wlf. A precedent is a past decision that binds later ones until it is overruled. No package name is reserved yet.
