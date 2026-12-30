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
