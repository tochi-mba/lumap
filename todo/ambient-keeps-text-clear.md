---
id: ambient-keeps-text-clear
title: Ambient pieces keep text and panels clear
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-09
---
On the rig a full-wall op-art piece drew over the notification band, the status panel and the clocks and made them unreadable; it was fixed by hand by rendering feathered dark windows into the video and blending it additively. Done: an ambient piece can be marked as backdrop; the compositor dims it under every text-bearing piece's surface (banner, clock, status) with a feathered margin, automatically, whatever the order.
