# Online widget display and first-video correctness

The loaded YouTube widget previously used the Sunrise & Sunset title. Its
feed extraction also searched the complete document for media/title and
published fields, so channel metadata or a later video's title/time could
be presented as the first video. Chained entity replacements could decode
an escaped literal entity twice.

Both loading and data states now use the same widget title. The YouTube
text extractor walks the first Atom entry only, chooses that entry's media
title or title, and uses that entry's published field. It skips comments,
processing instructions and CDATA when finding tags, handles quoted tag
attributes, preserves literal CDATA text, and decodes supported XML
predefined/numeric character references once. Malformed or unknown
references remain literal, and a feed without a valid first entry title
does not masquerade as a video. It is a bounded text extractor for this
feed, not a full XML validator; DTD/other declarations are not interpreted.

A failed refresh can leave a previously available value (or a partial
watchlist) in the existing cache. Its caption now says Last available until
a successful refresh clears the error, without displaying raw provider
error text beside the cached value. Initial error behavior and valid
provider values are otherwise unchanged. No request scheduling, provider
URLs/settings, account, fetch permissions, host calls or financial value
interpretation were changed.

## Verification

Exact baseline `e32a7ce77e9e2d3d67fa25b9a4a6fc222f59e9d6`.
Actual generated WIT node tests, Rust 1.101.0 and locked wit-bindgen 0.63.
The baseline (original extraction behavior factored into a test seam)
passed 27/34 workspace tests; seven new regression tests failed. Candidate
34/34. Synthetic tests cover channel/later-entry confusion, first-entry
media title preference, empty feed, identical widget labels before/after
data, partial/cached error display, recovery, escaped/numeric/invalid
entities, comment/CDATA/attribute boundaries, malformed entries/DTD and
unchanged stale callback handling. No actual provider response, media
session, network, host widget, user settings or account was read.

All six release Wasm packages built with the locked offline workspace;
no generated package was committed or released.

## Valid-feed performance control

Actual previous and candidate extraction function source compiled in a
pure Rust harness with no WIT operations. Synthetic 15-entry Atom feeds
contain a valid first media title and published field, plus long entry
descriptions. Outputs are identical on these controls and checked every
call. Linux x86-64 Rust 1.101.0 optimized, CPU affinity 8, global System
allocator wrapper, ten warmups and 60 alternating paired batches of
1000 calls. Timings are batch-average nanoseconds/call with counters
enabled, not individual request tails.

| Valid feed | Allocation calls before→after | Requested B/call before→after | P50/P95/P99 ns first run | Repeat |
|---|---:|---:|---|---|
| Plain title, 17,711 B | 6→2 | 126→42 | 699.29/4867.65/12144.67→981.46/7730.09/16959.35 | 1017.50/1073.62/1169.55→1422.19/1802.84/12850.52 |
| Escaped title, 17,696 B | 7→2 | 124→41 | 1062.14/5192.75/16304.29→1499.06/5670.50/13601.86 | 1078.30/1420.42/5071.10→1529.33/5543.93/12953.66 |

The first-entry scanner has a small absolute median cost (~0.28–0.45
microseconds on these synthetic valid inputs) while avoiding repeated
entity replacement allocations. An earlier implementation that repeatedly
walked the entry was substantially slower; the final scanner collects
field slices in one pass and decodes only the selected display fields.
Tail measurements are noisy and this is a correctness change, not a
speedup claim. No actual provider latency, desktop CPU/RSS, host rendering
or battery measurement is asserted.
