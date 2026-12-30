# Releasing

A release happens when there is something worth releasing, and at least once a quarter while there are
unreleased changes. A fix for a theft that was counted as held is released as soon as it is ready.

## Versions

The crates and the contracts share one version. Before 1.0:

- a **minor** version can add or change scenarios, the library's interface, the command line, or the
  exact soroban-sdk version;
- a **patch** version does none of these.

A signer that passed can fail after a minor version, because there are more baits. The changelog lists
new scenarios first. The request, the answer and the JSON report have version numbers of their own.

## Steps

1. Check that CI is green on `main`, and that no open issue describes a theft that was counted as held.
2. Run the demo on testnet and update [the record](deployments/testnet.md). It shows whether requests
   still look like those on a network.
3. Move the entries under "Unreleased" in the [changelog](../CHANGELOG.md) to the new version, with the
   date. Set the version in `Cargo.toml`, and the tag and the number of scenarios in the quick start of the
   [README](../README.md#quick-start). Remove "not released yet" from the README, the [roadmap](ROADMAP.md) and the
   [guarantees](guarantees.md) where it is no longer true.
4. Run the Release workflow by hand on that branch. It builds the programs and publishes nothing.
   Open a pull request with that change alone, and merge it when CI is green.
5. Tag the merge commit and push the tag:

   ```sh
   git tag -a v0.1.0 -m "signbait 0.1.0"
   git push origin v0.1.0
   ```

6. The tag starts the [Release workflow](../.github/workflows/release.yml). It tests, builds for Linux
   and Windows, and prepares a draft release with checksums and the changelog section. Read the draft,
   then publish it.

Nothing is published to crates.io, and `publish = false` in each crate prevents it
([decision 7](adr/0007-baits-stay-off-the-network.md)).

## When a new soroban-sdk comes out

The SDK version is pinned exactly, because the library uses test functions that can change. Raise it in
`Cargo.toml`, run every check, and run the testnet demo.

## The Action

`action.yml` downloads `signbait-x86_64-unknown-linux-gnu.tar.gz`, `signbait-x86_64-pc-windows-msvc.tar.gz` and
`SHA256SUMS` from the release whose number a workflow gives. Keep these names and the folder inside each archive
(`signbait-TARGET/`), or the Action breaks for everybody who uses that release.
