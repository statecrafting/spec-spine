# Verifier fixtures

Attestation payloads with the outcome that `spec-spine verify-attestation` must give for
each. A verifier of your own can be tested against the same bytes. Spec 103 defines the
set, and `crates/spec-spine-cli/tests/verifier_fixtures.rs` runs the shipped verifier
over it.

`index.json` lists the cases. Each case is a directory:

- `payload.json`: the bytes under test.
- `case.json`: what the bytes are, and the outcome and exit code to expect.
- `corpus/`: the specs the payload was computed from, when the outcome depends on them.

## Values that look wrong and are not

**`subject.attestationHash` is not the hash of the file beside it.** In every corpus
case it is the SHA-256 of `control-untampered/payload.json`, the untouched original that
the case derives from. For a changed payload the two differ on purpose, and a test
checks the value in every case.

**Most payloads are damaged on purpose.** When `bytes` is `mutated`, `mutation` names
the one change that was made. The version `0.0.1-fixture` in `tool-version-changed` is
such a change: it is the fault that the case is about, not a version that was missed.

## Changing the set

Do not edit a case by hand. `generate.py` writes them all with the engine built from this
tree:

```sh
cargo build --release --locked -p spec-spine-cli
python3 crates/spec-spine-core/fixtures/verifier/generate.py
```

It replaces the case directories and `index.json`, and leaves this file alone.
