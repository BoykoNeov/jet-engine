---
name: push-on-main-always
description: "User 2026-12-03 — work goes on main and is pushed there, always; no side/WIP branches, even when the work is mid-way and the gate is red"
metadata:
  node_type: memory
  type: feedback
  originSessionId: d3cc0671-55ee-4990-89b9-6f39aba5dc41
  modified: 2026-12-03T19:48:16.591Z
---

The user said "push on main, always" (2026-12-03), replying to a note that rung 111's work sat on an unpushed local
WIP branch (`rung111-fly-two-shafts-wip`, parked there by the previous session because its tree was red).

**Why:** an unpushed branch is work with no backup; the user wants every commit on GitHub, and wants it on `main`, not
on a branch they would have to know about.

**How to apply:** commit on `main` and push after each commit, including WIP commits whose gate is still red — say in
the commit message and in chat what is red and which step clears it. Do not open a side branch to hold red work. Still
ask before force-push, history rewrites, or branch deletion (the global rule). Refines [[always-commit-and-push]].
