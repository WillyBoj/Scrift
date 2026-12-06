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

## Licence

By contributing, you agree that your contribution is released under the
project's [GPL-3.0 licence](LICENSE).
