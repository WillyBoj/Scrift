# Contributing to Scrift

Thanks for helping. Scrift is a small project, so a short issue before a
large change saves everyone time.

## Reporting a bug

Open an [issue](https://github.com/WillyBoj/Scrift/issues) with:

- the Scrift version (File → About & updates) and your Windows version,
- what you did, what you expected, and what happened instead,
- if you can, a small `.scrift` or `.docx` file that shows the problem.
  Remove anything private first.

## Making a change

1. Fork the repository and make a branch.
2. Set up and run the app as described under
   [Build from source](docs/DEVELOPMENT.md#build-from-source).
3. Keep the change focused on one thing, and follow the style of the code
   around it.
4. Before opening a pull request, run:

   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets
   cargo test --release -p scrift-core
   cd app && npx tsc --noEmit
   ```

   The checks run again on GitHub for every pull request.
5. If you change what the user sees, update the [user guide](docs/GUIDE.md)
   too.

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

## Licence

By contributing, you agree that your contribution is released under the
project's [GPL-3.0 licence](LICENSE).
