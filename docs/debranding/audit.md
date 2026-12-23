# Real Mail debranding audit

Real Mail is independently maintained by Sebastiaan Scholtens (`Sebba1976`). This audit separates current product identity from the rights, engineering dependencies and data identifiers inherited from MailCraft. It does not transfer upstream authorship or establish release readiness.

## Baseline and coverage

The baseline is the working tree on commit `3f311d1455d345d17a5df64d713c659483ce9511` of [Sebba1976/RealMail](https://github.com/Sebba1976/RealMail/tree/3f311d1455d345d17a5df64d713c659483ce9511), inspected on 22 December 2026 before application cleanup edits. It includes the owner's then-uncommitted mandatory debranding instructions in `AGENTS.md`; its line numbers are therefore working-tree locators. The original tree was imported from a source ZIP; no upstream Git history was rewritten. The recorded upstream source is [UCSLabs/mailcraft](https://github.com/UCSLabs/mailcraft). An exact upstream source commit was not supplied with the ZIP and is not invented here.

The inventory covered all 3,390 tracked files, tracked filenames, and relevant untracked files. The only initial untracked file was the owner's `debranding prompt.txt`, containing the task request; it is excluded from commits. Git internals, build caches, downloads, private plans and mail/secrets were excluded. Existing unpublished build outputs are obsolete candidates and must not be distributed.

Case-insensitive text searches covered `MailCraft`, `UCSLabs`, `UCS Labs`, `UCS_Labs`, `ucs-labs`, `UCS Care Group`, `UCS-Care-Group`, `ucscaregroup.co.uk`, `mailcraft.work`, `billsecond`, `benandez`, `WordCraft`, `ArtCraft`, `GridCraft`, `PhotoCraft`, `PDFCraft`, `DesignCraft`, `craft-common-actions` and `storytold`. The shorter `mailcraft` term covers names, crate identifiers and URL variants. New variants discovered during review must be added to the final audit.

There were 41,586 matching lines in 2,724 files, containing 58,552 occurrences. A separate filename scan found 1,386 occurrences. Binary detection and an explicit image/font/archive-extension inventory recorded 404 binary or vector assets with byte counts and SHA-256 hashes. Text search alone cannot establish the contents of an image or installer.

| Initial classification | Occurrences |
|---|---:|
| Active branding/ownership | 15,579 |
| Operational service/trust | 300 |
| Required legal notice/provenance | 3,774 |
| Compatibility identifier | 30,770 |
| Historical/test evidence | 8,129 |

These are initial context-based classifications, not a claim that every ambiguous match has been resolved. The machine audit explicitly marks 31,727 occurrences for review. A review flag never authorizes deletion. Some lines contain both a compatibility path and visible branding; each occurrence must be reassessed against its actual producer and consumer before an edit. No global replacement is authorized by this inventory.

## Machine records

- [Text occurrences](baseline-references.csv.gz): gzip-compressed UTF-8 CSV, one occurrence per row, with path, line, column, match, category, reason, action, review flag and source context. Decompress with a gzip reader before opening as CSV. Line numbers refer to the baseline, not subsequent edits.
- [Filename occurrences](baseline-paths.csv): each matched path and its proposed treatment.
- [Binary/vector assets](baseline-binary-assets.csv): paths, sizes, hashes and proposed treatment. Inspection and artifact rechecks remain separate requirements.
- [Stage 1 changed paths](changed-files.csv): the exact added, modified and removed paths recorded in the DOCX appendix. The owner's unrelated scratch file is not included.

The records preserve evidence of removed material. They are not active application configuration or an asset redistribution permission. Hashes identify source assets without including the removed art itself.

The remaining 362 raster assets were screened on contact sheets: 329 Android snapshot references, 11 app-icon renders and 22 documentation images. Full-size inspection of the Android About/licences references and tray preview confirms current-name text and the old app mark still need treatment in stage 2. The old blue envelope/calendar icon is distinct from the four excluded UCS Labs monograms, but must be replaced by independently created fork branding. A thumbnail screen does not establish that all text or embedded artwork is compliant; affected snapshots need regeneration and actual distributables still require their own inspection. Each retained historical image needs a specific path and reason.

## Verified decisions and bounded exceptions

| Paths or exact occurrence | Category and treatment |
|---|---|
| `assets/trademarks/UCS_Labs_Monogram_v2.svg`, `UCS_Labs_Monogram_White_v2.svg`, `ucs-labs-monogram-128.png`, `ucs-labs-monogram-white-128.png` | Active ownership. Remove all four files, their About loader and publisher row, and the four attribution rows. Preserve factual rights in `TRADEMARKS.md`. Baseline hashes remain in the binary inventory. |
| `crates/ui-egui/src/dialogs.rs`, former `labs_mark` and publisher row | Active ownership. Remove embedded trademark bytes, texture cache and display code. Put accurate upstream acknowledgement and legal texts in a dedicated About tab. |
| `NOTICE`, `LICENSE-MIT`, `LICENSE-APACHE` | Required notices. Preserve original text, including MailCraft contributors, ArtCraft Team and WordCraft contributors. Fork copyright covers original fork work only. |
| Source-file leading `SPDX-FileCopyrightText: MailCraft contributors` | Required authorship. Retain these exact notices; they do not identify the current publisher. Source locations are enumerated in the machine record. Extend recognition of valid fork and combined notices without accepting arbitrary holders or licences. |
| `ATTRIBUTION.md`, retained asset rows; `assets/fonts/OFL-*.txt`; dictionary copyright in `NOTICE` | Legal provenance. Preserve actual asset authors, original source URLs and required licence texts. Rows for deleted assets leave the active asset table; their provenance remains in this audit and Git history. |
| `Cargo.toml`, `Cargo.lock`, `deny.toml`: `UCSLabs/winit`, revision `1477b126a8c3d3d2add446c93492454ba833074d` | Operational engineering dependency. Keep this exact repository/revision while the required patched dependency is retained. Do not substitute a nonexistent fork. Manifest, lock and source allowlist must agree. This is not an application service. |
| `contributors/contributors.json`, `contributors/people.toml`, `contributors/testers.toml` where present | Historical contributor data. Preserve supplied/generated authorship; do not relabel inherited contributors as fork staff or hand-edit generated statistics. Presentation must explain upstream provenance. |
| `crates/ui-egui/src/backstage.rs`: `CONTRIBUTORS_LINK` | Factual provenance. Keep the link to the actual upstream source contributor list and label it explicitly as upstream. It is a user-opened source link, not an application reporting endpoint. |
| `AGENTS.md`, this audit, `TRADEMARKS.md`, baseline records | Instructions and factual evidence. Upstream names are needed to specify exclusions and retained rights; they are not current publisher claims. |
| `xtask/src/assets_tests.rs`: synthetic `assets/trademarks/a.svg`, `b.png`, `c.png` | Security/licence regression evidence. Retain synthetic paths to prove excluded trademark files fail the asset gate even if someone adds attribution rows. No real artwork is embedded. |
| `crates/ui-egui/src/tests.rs::about_separates_current_maintainer_from_offline_legal_notices`: literal `Made by UCS Labs` | Negative presentation regression. Retain this exact string only to assert that the removed upstream publisher row is absent from About. It is test evidence, not shipped publisher text. |

This table is intentionally narrow. It does not exempt entire source or test directories. Other matching strings remain under review, including inherited test repository URLs that should become neutral fixtures unless they prove a real compatibility or rejection requirement.

## Stages and remaining review

1. **Inventory and legal/trademark cleanup:** inventory above; remove excluded art; add offline legal access; preserve copyrights and strengthen SPDX/asset checks. Record final verification in the accompanying DOCX.
2. **Product presentation and translations:** audit all visible desktop/mobile/web/CLI strings and metadata; replace the app icon with independent original art; regenerate catalogues and remove obsolete trademark strings. Inspect key screens in light and dark themes. Retained screenshots need accurate historical labels or fresh synthetic replacements.
3. **Services, governance, CI and packaging:** disable inherited CLA/funding control; review every upstream reporting, OAuth, update and publishing endpoint; review pinned shared actions; replace active maintainer/publisher/support claims. Audit package contents and required notices. Missing fork keys or unavailable platform checks block the affected release.
4. **Identifiers only after owner approval:** map each installer ID, credential namespace, config/data directory, executable and update channel to its producers and consumers. Propose a distinct owner-controlled identity with side-by-side installation and optional backup-based import. Keep existing identifiers until coordinated changes and legacy/clean-install regressions are ready; never silently reuse another application's credentials or overwrite either app's data.

The repository variable `REALMAIL_DEBRANDING_VERIFIED` is an additional fail-closed hold on automatic source publication while this work is incomplete. It does not replace CI, the final audit, package checks or signing. No previous unpublished package is promoted by these changes. Releases must identify the exact verified commit on `origin/main`; no force-push or tag replacement is permitted.

## Compatibility and rollback

The debranding changes no mailbox schema, protocol, account settings or command semantics. The separately authorised Windows test preview is compiled with REALMAIL_TEST_BUILD set: settings, opened-attachment cache and OS credentials use RealMail-Test and app/window notification identities use fork-specific test identifiers. Ordinary builds retain legacy identifiers. There is no automatic import, legacy-credential fallback or permanent migration. Removing the test profile is reversible and leaves legacy data untouched. Its legal tab is an additional view in the existing About dialog. Rollback means reverting the specific cleanup commit, not modifying mail data. A rollback that restores excluded trademarks is for local diagnosis only and must not be distributed.

The new source gate accepts only recognised upstream/fork copyright lines followed by the unchanged `MIT OR Apache-2.0` expression. Automatic header fixing must refuse unfamiliar existing SPDX notices. The asset gate rejects the excluded trademark directory even if an attribution row is supplied.

This work introduces no network access, sign-in scope, message rendering or secret persistence format changes. The preview uses a separate OS credential service, with a synthetic mock-store regression proving legacy credentials are neither read nor deleted. Existing CASA gaps remain documented and are not reclassified by debranding. The final release review must still check every applicable control and any unresolved owner configuration.

## Revision history

| Date | Change | Description |
|---|---|---|
| 2026-12-22 | minor | RM-D1: baseline occurrence, filename and binary inventories; explicit legal/trademark decisions and staged release hold. |

### Owner-authorised test preview (23 December 2026)

The owner prioritised an explicitly unsigned Windows portable prerelease while remaining presentation, licensing review and permanent identity work continues. This preview is a development build, not a signed production installer or an update-channel payload. It retains required licences and notices and excludes the removed artwork. Remaining upstream presentation is disclosed as inherited; no upstream affiliation or completed debranding is claimed. ActiveSync is library-level only and cannot yet be selected in the account wizard. The automatic source-publication hold remains enabled.
