<div align="center">
  <img src="assets/ologo.png" alt="Rust Office Suite logo" width="112" />
  <h1>Rust Office Suite</h1>
  <p><strong>One workspace. Four powerful applications. Built with Rust.</strong></p>
  <p>
    <img alt="Version 0.34.0" src="https://img.shields.io/badge/version-v0.34.0-2563eb?style=flat-square" />
    <img alt="Rust" src="https://img.shields.io/badge/built%20with-Rust-111827?style=flat-square&logo=rust" />
    <img alt="Windows" src="https://img.shields.io/badge/platform-Windows-0078d4?style=flat-square&logo=windows" />
    <img alt="Free for personal use" src="https://img.shields.io/badge/license-personal%20use-16a34a?style=flat-square" />
    <img alt="Development status" src="https://img.shields.io/badge/status-in%20development-orange?style=flat-square" />
  </p>
  <p><a href="https://github.com/Tishan-RK/Rust-Office-Suite/releases">Download for Windows</a> · <a href="#applications">Applications</a> · <a href="#screenshots">Screenshots</a> · <a href="#getting-started">Getting started</a> · <a href="#compatibility--limitations">Compatibility</a></p>
</div>

Rust Office Suite is a native Windows productivity suite with document editing, presentations, spreadsheets and PDF tools in a single tabbed workspace. Its goal is a cohesive, practical desktop experience with local file editing, familiar controls, light and dark appearance, and support for widely used office formats.

> **Current version: v0.34.0.** This is an active development project. Features are in varying stages of implementation and compatibility testing; it is not yet a production-certified replacement for other office suites.

<img src="assets/Screenshot%202027-01-01%20021350.png" alt="Rust Office Suite home screen with template gallery and four applications" width="100%" />

## Applications

<img src="assets/Screenshot%202027-01-01%20021501.png" alt="Documents, Presentations, Spreadsheets and PDF application shortcuts" width="100%" />

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/dlogo.png" alt="Documents logo" width="52" />
      <h3>Documents</h3>
      <p>Write and format rich documents with a paginated editing workspace.</p>
      <ul><li>DOCX editing and source-preserving workflows</li><li>Styles, paragraphs, lists, rulers and page layouts</li><li>Tables, charts, shapes, images and text boxes</li><li>Headers, footers, references and tracked changes</li></ul>
    </td>
    <td width="50%" valign="top">
      <img src="assets/plogo.png" alt="Presentations logo" width="52" />
      <h3>Presentations</h3>
      <p>Create slide decks and present them from the same workspace.</p>
      <ul><li>PPTX editing, layouts, themes and slide templates</li><li>Editable shapes, images, text and charts</li><li>Transitions, animations and presenter view</li><li>Embedded audio and video playback controls</li></ul>
    </td>
  </tr>
  <tr>
    <td valign="top">
      <img src="assets/slogo.png" alt="Spreadsheets logo" width="52" />
      <h3>Spreadsheets</h3>
      <p>Work with tabular data, calculations and visual analysis.</p>
      <ul><li>XLSX workbooks and CSV/TSV support</li><li>451 documented spreadsheet functions and formula tools</li><li>Tables, conditional formatting, sorting and filters</li><li>Charts, summaries and editable pivot tables</li></ul>
    </td>
    <td valign="top">
      <img src="assets/pelogo.png" alt="PDF logo" width="52" />
      <h3>PDF</h3>
      <p>Read, edit, annotate and organise PDF documents.</p>
      <ul><li>Text editing, images, drawing and annotations</li><li>Page extraction, rotation, merging and cropping</li><li>Forms, password controls and redaction tools</li><li>Drawn, typed, imported and certificate-based signing</li></ul>
    </td>
  </tr>
</table>

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="assets/Screenshot%202027-01-01%20021432.png" alt="Documents editing workspace" width="100%" /><br /><strong>Documents</strong></td>
    <td width="50%"><img src="assets/Screenshot%202027-01-01%20021422.png" alt="Presentations slide editor" width="100%" /><br /><strong>Presentations</strong></td>
  </tr>
  <tr>
    <td><img src="assets/Screenshot%202027-01-01%20021441.png" alt="Spreadsheets worksheet editor" width="100%" /><br /><strong>Spreadsheets</strong></td>
    <td><img src="assets/Screenshot%202027-01-01%20021449.png" alt="PDF editing workspace" width="100%" /><br /><strong>PDF</strong></td>
  </tr>
</table>

## What's new in v0.34.0

- Introduced the fourth application: a PDF editor with page editing, forms, comments, protection, redaction and digital signatures. Signature checking reports whether a file has changed since signing; subsequent changes are appended to the signed version.
- Added editable spreadsheet pivot tables with fields, filters, groups, totals, refresh and drill-down.
- Added embedded slide audio and video, including automatic or click-to-play playback, loop, volume and trimming.
- Introduced individual application logos throughout the workspace and Windows shortcuts.
- Prepared a per-user Windows installer and a portable distribution. The installer does not require administrator rights.

## Getting started

### Download for Windows (no build tools required)

Visit the [Releases page](https://github.com/Tishan-RK/Rust-Office-Suite/releases) for the v0.34.0 early-testing pre-release and download the available packages.

- **Installer:** `RustOfficeSuite-Setup-v0.34.0.exe` — a per-user Windows installation, designed not to require administrator rights.
- **Portable ZIP:** `RustOfficeSuite-Portable-v0.34.0.zip` — extract the archive and run `Portable\RustOfficeSuite.exe`; includes the bundled templates and licence notices.
- **SHA256SUMS.txt:** verifies the downloaded files against the published SHA-256 checksums.

The executables are unsigned and may trigger Windows security warnings. A full installation test and external Office compatibility testing remain incomplete. This is an early-testing release, not a production-certified replacement.

### Build from source (developers)

Requirements: Windows, a current Rust MSVC toolchain supporting Rust edition 2024, and the Visual Studio C++ build tools.

```powershell
git clone https://github.com/Tishan-RK/Rust-Office-Suite.git
cd Rust-Office-Suite
cargo build --release --locked
```

Run the release executable from `target\release\rust-office-suite.exe`, or build and launch with `cargo run --release --locked`.

Run the project tests with:

```powershell
cargo test --locked
```

## Compatibility & limitations

| Area | Current scope |
| --- | --- |
| Documents | DOCX support is under active development; legacy DOC conversion requires Word where supported. |
| Presentations | PPTX support; embedded media playback is supported, but online videos are preserved rather than played and rotated or cropped videos play upright and whole. |
| Spreadsheets | XLSX, CSV and TSV workflows; calculated pivot fields, custom manual groups, slicers and external sources may be preserved without editing. |
| PDF | Vertical text editing and Brotli-compressed PDFs are not supported; PDF button scripts are not run, and very long words in narrow boxes may wrap. |
| Not included | Macro execution, legacy XLS/PPT editing and cloud collaboration. |

**Testing status:** v0.34.0 has been checked with Microsoft's Open XML SDK and the Windows PDF component. External round-trip and visual compatibility testing for this version in Word, PowerPoint, Excel, WPS and Acrobat, a full installer installation, and physical printing are not yet completed. Keep backups of important files and verify exported or edited documents before relying on them.

## Project structure

```text
Rust-Office-Suite/
├── assets/      Application logos, icons and bundled font
├── src/         Suite, editors and document-format implementation
├── build.rs     Build configuration
├── Cargo.toml   Rust package and dependencies
└── Cargo.lock   Locked dependencies
```

## Feedback

Found a bug or have a suggestion? Open an [issue](https://github.com/Tishan-RK/Rust-Office-Suite/issues) with the version, Windows version, reproduction steps and a sample file if it is safe to share.

## Licensing

**Free for personal, non-commercial use.** Rust Office Suite is source-available under its [Personal Use License](LICENSE), not an open-source licence. Commercial use, redistribution and other rights remain reserved unless expressly permitted. Third-party dependencies and assets retain their own licences; the bundled Inter font retains its [SIL Open Font License](assets/Inter-OFL.txt).

---

<div align="center"><sub>Designed and developed by Tishan RK · Built with Rust</sub></div>
