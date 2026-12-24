+++
check     = "npm test -- reports/export"
triggers = [
  "An assumption's check fails.",
  "Export turns out to need a server endpoint.",
]

[[assumptions]]
text  = "All seven reports render through ReportTable."
check = "rg -l '<table' src/reports | wc -l"

[[blocks]]
outcome = "ReportTable exposes its visible rows as data."
check   = "npm test -- ReportTable"

[[blocks]]
outcome = "Export CSV downloads the visible rows."
check   = "npm test -- reports/export"
kill    = "Still failing after two attempts: stop and report."

[limits]
spend_usd = 15
time_min  = 90
attempts  = 3
+++

## Situation
All seven reports render through `ReportTable`; filtering is client-side.

## Approach
Build the CSV in the browser from the rows ReportTable already holds.

## Predicted result
Two small commits, no backend change, export test green within two attempts.
