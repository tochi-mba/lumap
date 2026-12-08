---
id: assistant-lab-ops
title: lumap-assistant: lumap's lab as weftai operations (python package, MCP server)
status: open
priority: 1
area: assistant
files: [docs/lab.md, scripts/lab/lab.py, .claude/skills/lumap-show/references/showtools.md]
depends: []
added: 2026-12-08
---
PR 2 of the assistant plan: python/lumap-assistant with HTTP and stdio transports, every lab route as a weftai operation (reads, wall writes one at a time, edits with approvals, vision), fit.py ported from showtools, describe --json writing ops.json, an MCP server, pytest against a fake lab, and an assistant CI job. Done: the PR is open, CI's assistant job is green and the MCP server lists the ops.
