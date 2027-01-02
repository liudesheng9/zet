# Historical Step 6 audit pairs

Owner: Xingtong Chen

The 25 entries come from the scheduling directories matching */finalize/audits/schedule-rev-50696* under D:\zt-digest. Each audit-plan.json identifies the scheduling report. Each final-report.json identifies the final report. Paths are relative to the evidence root. SHA-256 and byte counts cover the two provenance files, both reports and their six sidecars per book.

The comparison preserves Card order and identity and records changed fields. Address inventories agree throughout. Only the root bodies of johnson2000tunneling and syverson2011what changed. Their fault files also changed. This predates Certificate v1 and does not establish a live reuse rate.

The default integration test pins the LF-normalized manifest and the 23/2 split. Set ZT_HISTORICAL_STEP6_ROOT to the absolute evidence root and run cargo test --test historical_step6 in tools/zt-digest to recheck all original bytes and the per-Card differences. Missing requested evidence fails the test.
