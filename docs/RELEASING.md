# Making a release

A release is permanent: PyPI and crates.io take each version number once. So try everything first.

**Once, before the first release, in this order:**

- On GitHub, make an environment called `pypi` that asks for your approval. If you skip this, GitHub makes one that lets every tag through.
- On PyPI, add a [pending publisher](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/): project `timbrel`, owner `rhoekstr`, repository `timbrel`, workflow `release.yml`, environment `pypi`. The name becomes yours with the first release, so publish soon after.
- For Rust, confirm your email address on crates.io, and run `cargo login`.

**The first release also changes what the pages say.** In the README, the install line becomes `pip install timbrel`, and the line below it becomes "This needs Python 3.11 or later. On Linux, Mac and 64-bit Windows, that is all. Elsewhere, pip builds it with [Rust](https://rustup.rs) 1.98 or later." The line that pins a commit pins the version instead, as in `pip install timbrel==0.1.0a1`. In [RECORDINGS.md](RECORDINGS.md), the install line becomes `pip install "timbrel[recordings]"`. If the crates are published too, the README says `cargo add timbrel@` and the version, and the help in `crates/timbrel/src/lib.rs` names the version instead of `git`. Those change with every release.

1. Set the version in `Cargo.toml`, in all four places, and run `cargo check` so that `Cargo.lock` follows. An alpha is `0.1.0-alpha.1` there and becomes `0.1.0a1` on PyPI.
2. Put the date in `CHANGELOG.md`.
3. Push to `main`, and wait until every check passes.
4. Run the Release workflow by hand on GitHub. It builds the packages, installs each wheel and makes a sound with it, and stops before publishing. Try the source package by installing it yourself. For Rust, run `cargo publish --dry-run --package timbrel --package timbrel-notes --package timbrel-musicxml`.
5. Push the tag, such as `v0.1.0-alpha.1`. The same workflow builds everything again and, after your approval, publishes it to PyPI.
6. For Rust, run the command of step 4 again from the commit with the tag, without `--dry-run`.
