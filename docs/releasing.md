# Releasing spec-spine (maintainers)

> Four distribution paths ship together: **crates.io** (the library + CLI, and
> the path that unblocks bindings), **prebuilt binaries** (the `curl | sh` install
> path), **npm** (the same prebuilt binaries, repackaged so a TS/JS repo can
> `npm i -D spec-spine`; spec 006), and **PyPI** (the same binaries again, as
> platform wheels so a Python team can `uvx spec-spine`; spec 007). This is the
> maintainer runbook. Adopters do not read this; they read
> [adoption-guide.md](adoption-guide.md).

## Pre-flight

- [ ] Working tree clean and green: `cargo test --workspace --locked`.
- [ ] Self-governance green: `spec-spine compile && spec-spine index check &&
      spec-spine lint --fail-on-warn && spec-spine couple --base origin/main --head HEAD`.
- [ ] If the spec-020 derived-artifact merge driver is enabled on this clone
      (`./.githooks/enable-merge-driver.sh`), the binary is current
      (`cargo build --release --locked`) before merging the release-prep branch:
      the driver regenerates the committed artifacts by shelling out to
      `spec-spine compile && index`.
- [ ] Versions bumped consistently with `scripts/bump_version.py <version>`,
      then `scripts/bump_version.py --check <version>` is green. The script sets
      all three shims in lockstep: workspace `version` in the root `Cargo.toml`;
      `version` + the `optionalDependencies` pins in `npm/package.json` (the
      release workflow re-locks these to the tag via `--write-main`, but they
      should match in source); `version` in `py/pyproject.toml` (the workflow
      verifies this against the tag and fails loudly on a mismatch, the asymmetry
      that let v0.2.0's PyPI publish fail while npm/crates shipped). Schema-version
      constants in `spec-spine-types` are decoupled; bump them separately per
      [schema-versioning.md](schema-versioning.md) only if the schema changed.
- [ ] **The floor moves with the version** (specs 061 §3.8, 124), and here the
      floor is an exact pin (spec 156 §3.3): set `spec-spine.toml` `[meta]
      required_version` to `=<version>` and `pins.spec_spine` in
      `.statecraft/environment.json` to `<version>`, in the same change as the
      bump. `bump_version.py` touches neither. An engine of any other version
      then refuses with exit 2 naming the requirement, instead of judging a
      corpus it may not understand.
- [ ] **The release precedes the merge of the bump** (spec 208 §3.2). The gate
      installs the exactly pinned release, so the bump's pull request cannot
      pass until that release exists. Tag its head, publish all four channels,
      re-run its failed checks, then merge it. The tagged tree is the tree that
      merges: a later commit that changes an engine source or a schema needs a
      new version.
- [ ] **A version names one behavior** (spec 124): once `main` differs from a
      frozen or published candidate in any engine source or schema, `main`'s
      version moves off the candidate's, and the candidate is never recut to
      follow `main`. Record each built binary's identity with
      `scripts/reader-identity.sh <binary> <checkout>` (path, digest,
      revision, whether it is that checkout's current build, and the schema
      axes it emits), never from `--version` alone.
- [ ] `Cargo.lock` regenerated after the bump: `bump_version.py` rewrites the
      three manifests but not the lockfile, so the workspace crates' `version`
      entries in `Cargo.lock` go stale and every `--locked` command (including
      the next checklist item) fails until you run `cargo build` (or
      `cargo update --workspace`) and commit the resulting `Cargo.lock` change.
- [ ] `cargo package --workspace --locked` succeeds (it cross-verifies every
      crate from its packaged sources, in dependency order: the same check CI can
      run).
- [ ] **Packaged producer green** (spec 104): `./scripts/verify-packaged-producer.sh`.
      It packages the producer crates, unpacks them **outside** the workspace,
      builds a consumer against the unpacked sources, and asserts the spec 092
      producer contract through the public facade: the exact governance file
      set, the absence of any harness / root-instruction / hook / CI / Makefile
      output by name and by content, the `.gitignore` append marker,
      determinism and purity, and Statecraft's managed layout. It prints the
      source commit and each package's SHA-256; copy those into the release
      record.
      `cargo package` above proves the crate *builds* from its packaged
      sources. This proves it *behaves* from them, which is the question that
      was not being asked when `0.21.0` shipped a producer emitting `AGENTS.md`
      and `.claude/rules/` while a green workspace suite asserted it did not.
      It needs a reachable crates.io index or a warm Cargo cache: the consumer
      it builds is outside the workspace and off its lockfile, and it depends
      on `serde_json` to read the producer's output. The two crates under test
      come from local archives, so nothing about spec-spine is fetched; on an
      air-gapped runner the step still fails, for a reason about the runner.
- [ ] **Release verdict clean** (specs 089, 119):
      `./scripts/verify-sweep.sh --rev origin/main --release` from a clean
      checkout, against the merged revision being released. It runs every
      spec's `## Verification` block in an isolated worktree and accounts for
      all of them. With `--release` it exits on the **release verdict**, judged
      over the specs whose `implementation` is built (`complete`, `n-a`, or
      absent on a non-draft): 1 if any of those is `failed`, `not-declared` or
      `not-run`, whatever its `status`. Pending, in-progress and deferred specs
      still run, and their outcomes are listed under "Pending" in the report
      rather than counted; they are never `exempt`. Record the corpus counts
      from the same report next to the release verdict, so a pending spec's red
      block stays visible in the release record. The default run directory is
      new per run under `${XDG_CACHE_HOME:-$HOME/.cache}/spec-spine/sweeps/`,
      outside the macOS temporary tree, whose daily purge is the inferred
      cause of a mid-sweep build failure (candidate record 0.22.0 §12), and a
      rerun no longer clears an earlier run's report. This is the only thing that reruns a merged acceptance:
      `verify` is outside the gate chain on purpose, so a block invalidated by
      a later approved spec is red silently until this runs. Run it here, and
      again after merging any spec that carries `amends` or
      `amends_verification`, which is the crossing that staled every block
      specs 083-110 had to repair. A finding is a spec to file, not a line to
      relax; never edit an approved spec's block to make the sweep green (spec
      037, `AGENTS.md` "Adversarial prompt refusal").

## 1. crates.io: publish in dependency order

The crates depend on each other, so they must be published **leaf-first**. A
later crate can only publish once its dependency is live on the index:

```sh
cargo publish -p spec-spine-types     # 1. the leaf (DTOs, Config, schemas, Error)
cargo publish -p spec-spine-core      # 2. the engine (depends on types)
cargo publish -p spec-spine-cli       # 3. the binary (depends on core + types)
```

> **Order is load-bearing.** `cargo package -p spec-spine-core` fails with
> "no matching package named `spec-spine-types`" until `types` is on the index;
> that is expected, not a defect. Publish `types`, let the index update, then
> `core`, then `cli`. `cargo install spec-spine-cli` must then yield a working
> `spec-spine` binary.

All three crates are publish-clean by construction: full metadata
(`license = "Apache-2.0"`, `repository`, `homepage`, `description`, `keywords`,
`categories`), per-crate `README.md`, internal deps carry both `version` and
`path` (never path-only), and **no `publish = false`** on any shipped crate.

## 2. Prebuilt binaries: push a tag

The release workflow (`.github/workflows/release.yml`) is tag-gated:

```sh
git tag vX.Y.Z
git push origin vX.Y.Z
```

That builds a per-triple archive (with a `.sha256` sidecar) for all five
supported targets, `x86_64`/`aarch64` `apple-darwin`, `x86_64`/`aarch64`
`unknown-linux-gnu`, `x86_64-pc-windows-msvc`, each on a GitHub-hosted runner
(`x86_64-apple-darwin` cross-compiles on the Apple Silicon runner), and attaches
them to the GitHub Release.
[`install.sh`](../install.sh) (`curl | sh`) consumes those assets.

### Supply-chain artifacts (spec 019)

Each of the five archives ships with two supply-chain artifacts, generated in the
same `build` matrix (no second Rust build):

- a **per-target CycloneDX SBOM** (`spec-spine-<tag>-<triple>.cdx.json`) produced
  by `anchore/sbom-action` (syft) from the committed `Cargo.lock`, attached to
  the GitHub Release as a separate asset. A fail-closed check refuses to ship an
  SBOM with zero components.
- a **SLSA build-provenance attestation** over the archive, recorded in GitHub's
  attestation store via `actions/attest-build-provenance` (no long-lived token).
  Its Sigstore bundle is also attached to the GitHub Release as
  `spec-spine-<tag>-<triple>.<ext>.intoto.jsonl`, named after the archive it
  attests (spec 201, amending 019 §3 and §4).

`<ext>` is `tar.gz` for the four Unix triples and `zip` for
`x86_64-pc-windows-msvc`. Verify a downloaded archive offline, against its
attached bundle:

```sh
gh attestation verify spec-spine-<tag>-<triple>.<ext> \
  --bundle spec-spine-<tag>-<triple>.<ext>.intoto.jsonl \
  --repo statecrafting/spec-spine
```

or against the attestation store (needs the GitHub API):

```sh
gh attestation verify spec-spine-<tag>-<triple>.<ext> --repo statecrafting/spec-spine
```

**Signing is required (spec 201 §3.2).** Every `v*` tag is a signed release and
there is no opt-out. In the `build` job, a step before the attestation fails
when the OIDC token cannot be requested (`ACTIONS_ID_TOKEN_REQUEST_URL` or
`ACTIONS_ID_TOKEN_REQUEST_TOKEN` absent), and a step after it fails when the
bundle is absent or empty. Every publish job `needs: build`, so such a build
publishes nothing on any channel. The log line reads "refusing to publish an
unsigned release"; the remedy is to restore the workflow's `id-token: write`
permission (or the runner's OIDC access) and re-run the tag.

### verify-release: the release proves what it published (spec 201 §3.3)

After `publish`, the `verify-release` job downloads the assets of the GitHub
Release for the tag (what a consumer downloads, not the build artifacts) and
fails the workflow run unless, for each of the five triples:

1. the archive, its `.sha256`, its `.cdx.json` and its `.intoto.jsonl` are all
   present and non-empty;
2. the archive's SHA-256 equals its `.sha256` sidecar;
3. `gh attestation verify` passes against the attached bundle (`--bundle`);
4. `gh attestation verify` passes against the attestation store (no
   `--bundle`).

It reports every failing check before it exits, not just the first. It
**unpublishes nothing**: the release, and whatever crates.io, npm and PyPI
published from the same build, stay live. A red `verify-release` is a
maintainer's call:

- Read the job log; each failure is an `::error` line naming the asset and the
  check.
- A missing or truncated asset that the build artifact still holds can be
  re-attached with `gh release upload <tag> <file> --clobber`, then verified by
  hand with the commands above. Re-running `verify-release` against a
  re-uploaded asset is not automated (spec 201 §4).
- A checksum or attestation that does not verify means the published archive is
  not the one the build attested. Mark the GitHub Release as a pre-release or
  delete its assets so `install.sh` stops serving them, and cut a new patch
  version; never recut the same tag.

These steps run only on a `v*` tag (the release workflow is tag-gated), so they
are not exercised by PR CI; if the pinned action versions move, sanity-check them
before the next release.

## 3. npm: the binary-distribution shim (spec 006)

The same `v*` tag drives the `publish-npm` job. It does **not** rebuild Rust: it
downloads the build matrix's archives and repackages them as npm packages, then
publishes them. It is a binary shim (a launcher that exec's the prebuilt binary),
**not** a native addon.

The shape (esbuild / biome / turbo model):

- a main package **`spec-spine`** whose `bin` is a tiny launcher
  (`npm/bin/spec-spine.js`);
- five **platform packages** `@spec-spine/cli-<os>-<cpu>`, each carrying one
  prebuilt binary, `os`/`cpu`-gated and listed as `optionalDependencies` of the
  main package, **version-locked** to the tag (npm `X.Y.Z` ⇔ `vX.Y.Z` assets).

There is **no `postinstall`**, so it installs under `npm ci --ignore-scripts` and
offline. The `npm/scripts/generate-platform-packages.js` generator assembles the
platform packages from the archives at publish time; binaries and generated
packages are never committed.

The job publishes every package with **npm provenance** (`--provenance`) and is
**idempotent**: a version already live is skipped only when it carries a
provenance attestation; one without it fails the run and is never republished
(spec 209). It authenticates through **npm trusted publishing** (OIDC) only;
there is no stored token to fall back to (spec 238). **First-time human setup
(once):**

```sh
# 1. Create the @spec-spine org on npm (Settings -> Add Organization), so the
#    scoped platform packages @spec-spine/cli-* can be published.
# 2. For spec-spine and each @spec-spine/cli-* package: Settings -> Trusted
#    Publisher -> GitHub Actions: statecrafting/spec-spine, workflow
#    release.yml, environment npm-publish, `npm publish` allowed. npm checks
#    nothing when you save, and a new publisher expires unless a publish
#    succeeds through it within two days, so set it up just before a release.
```

If npm refuses a package, the job stops there with `ENEEDAUTH` or `E403`; the
packages before it stay published and the other registries are not affected.
Correct that package's trusted publisher, then run
`gh run rerun <run-id> --failed`: the packages already live with provenance are
skipped. A rerun uses the workflow at the tag, so a token added to the workflow
later cannot rescue a release that is already tagged.

crates.io follows the same rule: `publish-crates` runs in the `crates-publish`
Environment and exchanges its OIDC token through
`rust-lang/crates-io-auth-action` (configure a trusted publisher for each crate
naming `release.yml` and `crates-publish`), with `CARGO_REGISTRY_TOKEN` as the
fallback.

Every `v*` tag publishes npm alongside crates.io and the
GitHub Release. Verify a release with:

```sh
npm view spec-spine@<version> version          # main package live
npm view spec-spine@<version> dist.attestations.provenance.predicateType  # SLSA provenance
npm view @spec-spine/cli-darwin-arm64@<version> version
npx spec-spine@<version> --version             # end-to-end smoke
```

Local dry-run before tagging (no publish, no network): from `npm/`, run
`npm test` (the platform-mapping unit test) and `npm run smoke` (builds the host
binary, packs + installs both packages into a throwaway project, and runs
`spec-spine --version` through the launcher).

## 4. PyPI: the wheel shim (spec 007)

The same `v*` tag drives the `publish-pypi` job. Like npm, it does **not**
rebuild Rust: it downloads the build matrix's archives and repackages them, here
as **five platform wheels + one sdist** under a single `spec-spine` PyPI
project. The wheel platform tag is the selector (the Python analogue of npm's
`os`/`cpu` fields): pip/uv install only the wheel matching the host, and each
wheel carries its prebuilt binary in the `*.data/scripts/` directory so the
binary lands directly on `PATH` as the `spec-spine` command. There is no Python
in the run path, no postinstall, and no network at install. Unsupported hosts
(musl/Alpine, win-arm64, 32-bit) match no wheel and fall to the sdist, whose
`spec-spine` entry point refuses clearly and points at
`cargo install spec-spine-cli`.

The `py/scripts/generate_wheels.py` generator assembles the wheels from the
archives at publish time; binaries, wheels, and the sdist are never committed.

The job is **idempotent** (`skip-existing: true` makes re-running a tag skip
artifacts already on PyPI) and **gated on the repository variable
`PYPI_TRUSTED_PUBLISHING`** (a variable, not a secret: Trusted Publishing has no
token to detect). Absent or not `'true'`, the job is a clean no-op. **First-time human setup (once):**

```sh
# 1. On PyPI, register this repo as a Trusted Publisher for the `spec-spine`
#    project (for the not-yet-existing project: Account → Publishing → "Add a
#    new pending publisher"): owner bartekus, repo spec-spine, workflow
#    release.yml, environment pypi. The first publish then creates the project.
# 2. Create the matching `pypi` environment in this repo
#    (Settings → Environments → New environment).
# 3. Set the repository variable PYPI_TRUSTED_PUBLISHING=true
#    (Settings → Secrets and variables → Actions → Variables).
```

Publishing uses OIDC Trusted Publishing with PEP 740 attestations, so no
long-lived token lives in the repo. If OIDC is ever unavailable, the documented
fallback is a `PYPI_API_TOKEN` secret + `twine upload --skip-existing`; see the
comment block at the bottom of `release.yml`.

Once the variable is set, every `v*` tag publishes PyPI alongside npm, crates.io,
and the GitHub Release. Verify a release with:

```sh
pip index versions spec-spine            # versions live on PyPI
uvx spec-spine@<version> --version       # end-to-end smoke through a wheel
```

Local dry-run before tagging (no publish): from `py/`, run
`PYTHONPATH=src python3 -m unittest discover -s test` (the platform-mapping unit
test) and `./scripts/smoke_test.sh` (builds the host binary, generates the host
platform wheel, installs it into a throwaway env with uv or pip, and runs
`spec-spine --version` through the installed binary).

## 5. Determinism gate

`.github/workflows/determinism.yml` proves the emitted registry + index **shard
trees** (it folds every shard's path and content into one tree digest, incl.
tree-sitter symbol line-spans) are **byte-identical across four triples**
(`x86_64-apple-darwin` is intentionally omitted: its two
dimensions, x86_64 and apple-darwin, are each proven by another leg, and the
deprecated Intel macOS runner queues badly): the empirical backstop for the
"identical-on-every-triple" claim, beyond merely pinning the grammars exact. The
release workflow still builds and ships all five archives. Keep this gate green;
a span drift on any platform fails it.

## Schema / version bumps

Follow [schema-versioning.md](schema-versioning.md): MINOR = additive only;
MAJOR = breaking (loaders reject an unknown MAJOR). Bump the schema-version
constants and the embedded schemas together so the conformance test (which fails
the **build** on mismatch) stays the source of truth.
