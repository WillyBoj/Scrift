# Security

Scrift opens files people send each other (`.scrift` and `.docx`
documents, `.bib` and `.ris` libraries, citation styles and images), so a
crafted file must never be able to harm the PC it is opened on.

## Reporting a problem

Please don't open a public issue for a security problem. Report it
privately through
[GitHub's private vulnerability reporting](https://github.com/WillyBoj/Scrift/security/advisories/new),
with a description and, if possible, a file that shows it. You'll get an
answer as soon as possible, and the fix will be released as an update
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
  checked for known vulnerabilities and licences on every pull request
  and weekly (`cargo deny`, `npm audit`), and Dependabot opens a pull request
  for a security fix; see
  [CONTRIBUTING.md](CONTRIBUTING.md#adding-or-updating-a-package).
