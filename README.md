# synth-multiagent

The library validates static, simulated handoff records by comparing revision identifiers. Equal identifiers are verified, unequal identifiers indicate a revision, and missing identifiers produce uncertainty. The example below also compares simulated review receipts with the final document's bytes.

The toy fixtures are project-authored synthetic records. A seed deterministically rotates their order; it does not generate data. There is no agent orchestration, external service, or execution infrastructure.

Run `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings`. The tests repeat seed 7 and compare each run with independently specified outcomes. These examples establish no dataset or training eligibility.

## Content-bound toy document review

Run `cargo run --offline --locked --quiet --example toy_document_review` from
the repository root. Offline execution requires Cargo's local cache to already
contain the dependencies pinned in `Cargo.lock`. The demo replays seed 7 for fixture `RM-2863/v1`. It
checks its results against an independent verdict table keyed by case ID.
Two offline runs matched across all five case IDs. The replay prints candidate
evidence separately from the rejected and unverified evidence.

| Case | Coverage | Decision |
| --- | --- | --- |
| `unchanged` | Covered | Passed |
| `reused-id` | Content mismatch | Rejected because the reviewed digest differs |
| `newer-revision` | Another review required | Rejected because the receipt covers an older revision |
| `false-completion` | Covered | Rejected because the proposal names the wrong revision |
| `missing-review` | Missing evidence | Unverified |

Totals are 1 passed, 3 rejected, and 1 unverified. The stdout SHA-256, after
joining lines with LF and omitting the final newline, is
`968a21992aea98fa20a54ef21caabee1d6d87df323a5f1ffda8c1ad1224b99f4`.
The command emits the replay evidence to stdout.

The toy document bytes are UTF-8 without a BOM, with LF line endings and a
final LF. SHA-256 binds the review receipt to those bytes, alongside its
revision ID. The input, simulated proposal, and verifier result each have a
SHA-256 over the UTF-8 bytes of the field value. Strip the surrounding quotes
and decode all Rust debug-string escapes, including `\n` and `\"`, before
hashing. Preserve the field value's final LF. The unchanged and false-completion cases share
the exact input. The false completion names a different revision. A new
revision requires review even when its bytes match the earlier revision.

The source base is `da7a7a3f765112ca269762f7aeda99cc3bf6d450`.
Review coverage describes the receipt independently of the proposal decision.
Digest equality checks byte identity against the simulated receipt. Semantic
equivalence, document authenticity, and reviewer identity are outside its scope.
This static trace has no tool-action transcript, shared training-view
projection, teacher identity or provider evidence, or admission decision.

### Fixture rights

The documents, receipts and simulated responses in
`examples/toy_document_review.rs` were authored for this repository without
external source material. Family `toy-document-review` is held out for local
verification. No training or redistribution grant is asserted by this fixture.

## Worker decomposition and handoff

Run `cargo run --offline --locked --quiet --example worker_handoff` at the
PR commit with cached dependencies. Record `git rev-parse HEAD` alongside
stdout for the exact producer revision. The header identifies the source
base. Two runs on Rust 1.99.1 matched after joining stdout lines with LF
and omitting the last newline. Normalized UTF-8 SHA-256 was
`b17de7efabfdbe72d1b3b199f98ae9d72d9a81c5fa4e9c0f58c45e9bd859ea72`.

Each seed selects a separately authored source and answer key. All variants
and both modes of a source stay in one split. Counts below are **per mode**.

| Family | Development | Held out | Passed | Rejected | Unverified |
| --- | --- | --- | ---: | ---: | ---: |
| notice-index/v1 | 11 | 17 | 2 | 6 | 2 |
| stock-balance/v1 | 23 | 29 | 2 | 6 | 2 |

Each mode replays four tasks with five proposals apiece. Each attempt has
three actions. Write AB, write BC, then submit the draft or stop. Worker
one performs both writes alone in Single mode. In Coordinated mode worker
two owns BC. Both writers must supply B correctly to earn that field.
The paired simulation holds responses fixed to isolate ownership checks.
Equal scores provide no evidence of a coordination advantage.

Only `input` is the task prompt. Keep the fixture source, case IDs, hashes,
answer keys and verdicts outside worker inputs. The verifier checks ownership
and counts correct fields against separate snapshots. The shared first-stage
review checks revision 1 and SHA-256 of three UTF-8 fields joined by LF
without a trailing LF. A conflicting B or absent C rejects a completion
even with a correct artifact. A swapped final artifact fails despite full
coverage. A stop with missing C remains unverified.

For auditing, key rows by family, split, seed, mode and case. Hash decoded
input, output and evidence strings as UTF-8 as in the first pilot. The
fixture digest covers colon-separated family, split, decimal seed, input,
Rust debug proposals and debug answer key in that order.

### Worker fixture rights

All sources and responses in `examples/worker_handoff.rs` are fresh,
project-authored simulations with no external data, model or provider.
No training or redistribution permission is asserted.

### Coordinator handoff

**Ready for offline review** under [Factory #564](https://github.com/rmems/synthetic-factory/issues/564).
On development seeds only, inspect `complete` for SFT, pair it with
`false-completion` under the same input and mode for DPO, and use independently
passed/rejected outcomes as potential reward labels. Exclude stops and
reserve held-out sources for evaluation.

**Blocked for downstream use.**

- [#559](https://github.com/rmems/synthetic-factory/issues/559) can use family,
  seed and case as pack lineage. There is no licensed message-based
  `training_view` or tool observation stream.
- [#565](https://github.com/rmems/synthetic-factory/issues/565) can inspect
  source revision, fixture digest, split and replay evidence. Family names
  span splits despite disjoint sources. Family isolation, route rights and
  a bound Factory replay manifest remain unresolved.
- [#566](https://github.com/rmems/synthetic-factory/issues/566) has no teacher
  checkpoint, action protocol or independent provider evidence here.
  No export, admission, live calls or training were performed.
