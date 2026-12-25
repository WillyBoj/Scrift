Licence texts that the packages themselves leave out, or that cover things
inside Scrift that are not packages. `app/scripts/licences.mjs` puts them on
the "Third-party licences" page (File → About & updates) together with the
licences of every package, each time Scrift is built.

- `Typst-NOTICE.txt`: the NOTICE file of Typst. It is in Typst's repository
  but not in its packages. **Fetch it again when Typst is upgraded**:
  `https://raw.githubusercontent.com/typst/typst/v<version>/NOTICE`. The
  build stops if `TYPST_NOTICE` in the script and the Typst version differ.
- `KaTeX-fonts.txt`: the fonts of the equation field (they come with MathLive).
- `WebView2.txt`: Microsoft's WebView2 loader, part of the Windows version.
- `Apache-2.0.txt`, `MPL-2.0.txt`, `CC-BY-SA-3.0.txt`: standard texts.
