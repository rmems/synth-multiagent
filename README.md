# synth-multiagent

This offline pilot validates static, simulated handoff records for benign documents. It compares the reviewed and final revision identifiers: equal identifiers are verified, unequal identifiers indicate a revision, and missing identifiers produce uncertainty. It does not verify document contents, authenticity, or the provenance of revision identifiers.

The toy fixtures are project-authored synthetic records. A seed deterministically rotates their order; it does not generate data. There is no agent orchestration, external service, or execution infrastructure.

Run `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings`. The tests repeat seed 7 and compare each run with independently specified outcomes. These examples establish no dataset or training eligibility.
