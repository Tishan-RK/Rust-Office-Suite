# Rust Office Suite v0.34.0

Run RustOfficeSuite-Setup-v0.34.0.exe to install, or Portable\RustOfficeSuite.exe to use it without installation. Then choose Documents, Presentations, Spreadsheets or PDF, or open a file.




## What is new in v0.34.0 - PDF editor, pivot tables, sound and video, installation
- PDF is the fourth program. Change existing text in place (the paragraph flows again in its own font), add text, move, replace or delete pictures and drawings, find and replace, spelling. Comments, highlights, drawing, stamps. Turn, move, delete, extract, split, join, crop and number pages. Fill in forms and make new ones. Passwords, limits, real blacking out, removing private details. Save as PDF, Word, text or pictures.
- Signing: draw, type or load your signature and place it, or sign with a certificate. Check signatures shows whether a file was changed since. Changes to a signed file are added behind the signed version.
- Presentations: put sound and video on slides, play them in the show, start by themselves or on a click, repeat, volume, cut the start and end.
- Spreadsheets: make and change real Excel pivot tables: fields for rows, columns, values and filters, subtotals, totals, groups, layouts, styles, refresh, show the rows behind a number.
- Every program has its own logo, on the start screen, tabs, files and shortcuts.
- RustOfficeSuite-Setup installs the suite with a proper setup window, for the current user only, without administrator rights. It can be removed in the settings of Windows. The folder Portable holds the program without installation.
- Limits: PDF text that runs from top to bottom cannot be changed; words too long for a very narrow box are broken; scripts in PDF buttons are not run; PDF files packed with Brotli are not opened. Pivot tables with calculated fields, groups made by hand, slicers or outside data are kept but not changed. Online videos are kept, not played. Turned or cropped videos play upright and whole.
- Not included: running macros; .xls and .ppt; .doc without Word; cloud.
- Checked with Microsoft's Open XML SDK and the PDF component of Windows. Not yet opened in Word, PowerPoint, Excel, WPS or Acrobat, and not yet printed on paper. The setup was tested in a separate folder, not yet as a full installation.
