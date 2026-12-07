---
name: memory-index-policy
description: "How MEMORY.md is kept: one hook per line, line and BYTE budgets, where overflow goes — moved out of MEMORY.md's header on 2026-12-07"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 161ee93f-e2d3-4dd3-8d54-1b1564c8de99
  modified: 2026-12-07T10:22:19.121Z
---

One line per entry — the **hook only**, and one lesson per hook. Detail lives in the linked file; never re-expand
those lines. A rung hook carries the **process lesson** (what went wrong, what to do differently), never the physical
headline — that is already in CLAUDE.md's rung table, which loads beside the index. Rung entries follow that table's
families and numbering.

**Line budget: 140 lines** (lowered 2026-10-16 to match the memory hook; it was 200 from 2026-09-03, raised then
from the ~140 the file had been held to and had already passed: 156 lines, 201 memory files). Stated, not enforced:
the repo's size guard covers CLAUDE.md, not this file. **Legitimate growth is one line per new entry. Illegitimate
growth is a line that restates the file it links.** If the budget trips, compact — move detail into the entry, or
behind a status pointer — and judge any raise against which of the two it is.

**A BYTE limit binds too**: the index is read up to ~24.4 KB, and a hook asks for compaction below ~17.1 KB once it
nears that. History: 2026-09-26 at 22.8 KB the Rust-port slice lines moved to `rust-port-slice-index.md` (new slices
and step links go THERE). 2026-12-07 at 20.3 KB: this header moved here, the Rust-port lesson lines moved to
`rust-port-lessons-index.md`, and the Windows-hazards hook was cut to a short hook (its list lives in its file).

**Why:** the index is loaded every session; a line that restates its file costs context every time and pushes the
index past the read limit, where entries silently stop loading.
**How to apply:** when adding an entry, write a hook ≤ ~200 bytes; when the hook warns, move a whole section behind
one pointer line rather than trimming words everywhere.
