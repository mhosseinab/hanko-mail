# Deploy deltas — calendar

Changes outside the code that the code needs, one row per step with a non-`none` Deploy delta.
HankoMail is a desktop app: there is no server and no staging, so a delta is a console setting
(Google Cloud, Microsoft Entra), the website, or CI. Appended by the `integrator` at merge.
Types: **codified** (repo config), **scripted** (a CLI line a human runs — verbatim), **manual**
(console action — runbook line; ≤ 2 per review checkpoint). The human applies scripted and manual
rows.

| Step | Type | What | How to apply | Status |
|---|---|---|---|---|

Status values: `pending` → `applied(<date>)`.
