# Security

Scrift opens files people send each other (`.scrift` and `.docx`
documents, `.bib` and `.ris` libraries, citation styles and images), so a
crafted file must never be able to harm the PC it is opened on.

## Reporting a problem

Please don't describe a security problem in a public issue. Instead,
[open an issue](https://github.com/WillyBoj/Scrift/issues/new) titled
"Security contact" that only says you have something to report, with no
details. You'll be given a private way to send the description and, if
possible, a file that shows it. The fix will be released as an update
before the problem is made public.

## Supported versions

Only the latest release gets fixes. Installed copies update themselves.

## What Scrift already does

- Zip files (`.scrift` and `.docx`) are unpacked with size limits, and
  file names that would escape the document are refused.
- Document text reaches Typst only through escaping, so text in a
  document can't run Typst code.
- The app window has a strict content security policy and only the
  permissions it needs.
- Updates are accepted only when signed with the project's update key.
- The packages Scrift is built from are locked to exact versions and
  checked for known vulnerabilities and licences before every release
  (`cargo deny`, `npm audit`); see
  [CONTRIBUTING.md](CONTRIBUTING.md#adding-or-updating-a-package).
