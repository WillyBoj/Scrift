# Contributing to Scrift

Thanks for helping. Scrift is a small project, so a short issue before a
large change saves everyone time.

## Reporting a bug

Open an [issue](https://github.com/WillyBoj/Scrift/issues) with:

- the Scrift version (File → About & updates) and your Windows version,
- what you did, what you expected, and what happened instead,
- if you can, a small `.scrift` or `.docx` file that shows the problem.
  Remove anything private first.

## How the pieces fit

- `core` is the engine. It turns the editor's document (ProseMirror JSON)
  into Typst source, typesets it, and handles PDF export, Word in and out,
  and the `.scrift` file format. It has no window, so most fixes can be
  tested here with `cargo test`.
- `app/src` is the window: the TipTap editor, the ribbon and the panels.
- `app/src-tauri` is the Rust side of the app: the commands the window
  calls, saving and crash recovery, and shared editing.

Text from documents always reaches Typst through the escaping in
`core/src/convert.rs`, never as raw code (except in the explicit
*Typst code* block). Please keep it that way. The converter tests in
`core/tests/convert.rs` check this.

## Adding or updating a package

Every package is code that runs on the user's computer, so new ones are
looked at before they are added:

- **Is it needed?** A few lines of our own code beat a package for a small
  job.
- **Is it alive and trusted?** Recent releases, more than one maintainer
  or a known organisation, many users (downloads on crates.io or npm), and
  a public repository that matches the package.
- **Is the name right?** Check the spelling against the package's own
  page; look-alike names are a known trick.
- **Licence:** it must fit GPL-3.0 (`deny.toml` lists the allowed ones).
- **What it pulls in:** `cargo tree -p <crate>` or `npm ls <package>`
  after adding it; prefer packages with few dependencies of their own.
- **Install scripts (npm):** a package that runs a script when installed
  needs a good reason.

Say in the pull request which packages you added and why. Versions are
locked (`Cargo.lock`, `app/package-lock.json`), and both lock files are
committed: CI builds with `--locked` and `npm ci`, so a version only
changes in a commit someone can see.

Before every release the *Dependencies* workflow checks the Rust crates
with `cargo deny check` (known vulnerabilities, licences, crates only from
crates.io) and the npm packages with `npm audit`, together with the code
checks; the release is not built if either fails. Both can also be run by
hand from the Actions tab. Dependabot
opens a pull request only for a security fix (grouped per ecosystem), never
just because a newer version exists.

### Before a release

Packages are updated on purpose, once per release, and only when the
update is useful and safe:

1. Run *Actions → Dependencies → Run workflow*. The run's summary lists
   the crates and npm packages that have newer versions.
2. Take patch and minor updates that fix something or that a feature
   needs. Leave major versions (and 0.x minor jumps in Rust) for a
   release of their own, after reading the changelog.
3. Build, run the tests and open a few documents before tagging.

Typst is the exception: it is upgraded by hand, one version per release,
because documents can typeset differently after an upgrade.

## Licence

By contributing, you agree that your contribution is released under the
project's [GPL-3.0 licence](LICENSE).
