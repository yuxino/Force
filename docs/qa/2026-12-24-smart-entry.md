# Smart entry regression and release check

- Reproduced partial writes before the fix: a valid task followed by an unavailable activity returned an error but persisted the first task.
- After the fix, the same regression verifies neither task exists after failure; correcting the unavailable activity and retrying creates exactly two tasks.
- A mixed batch covers records, plans, tasks and moments. A forced SQLite trigger failure on the final insert verifies all earlier writes roll back and an existing task is unchanged. Removing the trigger and retrying writes exactly four entries; database schema is unchanged.
- On macOS arm64 with isolated synthetic test data: strict Clippy and workspace checks pass (104 app + 151 core + 2 process tests); opt-in GPUI checks pass (392 tests, including the app tests). The explicit live provider smoke check is intentionally ignored; no paid API call or real credentials were used.
- Actual signed Force Dev preview showed the local mock's HTTP 402 response as a clear balance/credit message, without exposing its fabricated secret or supplied response text. The preview retained the draft and disabled writing. Usage tracking was inspected with tracking off and no window-title permission. No formal app data was used.
- Cross-platform release CI and installer checks are separate gates. See the GitHub Actions run for final results.
