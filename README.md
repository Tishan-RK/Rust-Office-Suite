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

## What is new in v0.33.0 - Three equal programs, one theme, clear cell lines
- Spreadsheets: the lines between the cells are clearly darker, and the ready-made spreadsheets show them too (View > Grid lines switches them off).
- Light or dark now applies to every open file, every window and the start screen at once, wherever you switch it, and is remembered.
- Start screen: Document, Presentation and Spreadsheet side by side, ready-made files of each kind, and a page for each with its own recent files.
- The + beside the tabs asks what to make. Tabs show what kind of file they hold. File > New offers files of the same kind.
- Six ready-made presentations with example slides, charts and notes: business plan, project report, sales review, lesson, research talk, team meeting.
- Not included: changing Excel pivot tables; running macros; sound and video playback; .doc, .xls, .ppt without Word; cloud.
- Checked with Microsoft's Open XML SDK. Not yet opened in Word, WPS, PowerPoint or Excel, and not yet printed on paper.

## What is new in v0.32.0 - Presenter view and summaries
- Presentations: Presenter view (Slide show tab, Alt+F5) shows you this slide, the next step or slide, your notes in the size you like, the time that has passed and the clock. With a second screen the show itself runs there; with one screen you see only the presenter view.
- Spreadsheets: Data > Summary adds up a list by the values of one or two columns on a new sheet: sum, number of rows, average, largest or smallest. It is made of formulas, so it follows the list; if the list is a table, new rows count at once. Rows whose chosen columns are empty are left out.
- Fixed: a new sheet pushed the other sheet tabs out of sight although there was room.
- Not included: pivot tables of Excel can be kept in a file but not changed; running macros; sound and video playback; .doc, .xls, .ppt; cloud.
- Checked with Microsoft's Open XML SDK. The second screen was not tried with two real screens. Not yet opened in Word, WPS, PowerPoint or Excel, and not yet printed on paper.

## What is new in v0.31.0 - Documents
- Tab stops of every kind with leaders, set on the ruler or in a window; lists with up to nine levels, restart, continue and start at; borders and shading of paragraphs; Contents with dotted lines to the page numbers.
- Headers and footers are edited on the page: double-click them, or Insert > Header. Every section can have its own, with another first page and other even pages, pictures, tables, page numbers in several forms and a start number. Those of opened Word files are shown and can be changed.
- Tables inside the cells of tables are shown, can be added and changed: click into one to work in it, click beside it or press Esc to go on.
- Pictures and charts can be part of a group. "Edit text" changes the words of a group.
- SmartArt from Word is shown as shapes. Unchanged it stays SmartArt in the file; once changed it is saved as a group of shapes.
- Limits: a table in a cell cannot run over two pages, and very long ones appear as a label; tables three levels deep can be seen but not changed.
- Not included: running macros (they stay in the file), pivot tables, presenter view, sound and video playback, .doc, .xls, .ppt and OpenDocument files where not named elsewhere, cloud.
- Checked with Microsoft's Open XML SDK. Not yet opened in Word, WPS, PowerPoint or Excel, and not yet printed on paper.

## What is new in v0.30.0 - Spreadsheets
- Spreadsheets opens and saves Excel workbooks (.xlsx), and workbooks with macros (.xlsm: the macros stay in the file but never run). Templates (.xltx) open as a new workbook. .csv and .tsv files open and can be written.
- 451 functions with help while typing, pointing at cells, names, results that fill several cells, array formulas, "what it uses" and "what uses it", reaching a wanted value.
- Number formats, borders, fills, cell styles, joined and turned cells, conditions with colours, bars and icons, tables with filters and totals, sorting, filters, removing duplicates, splitting text, input rules with lists, outline groups.
- Charts follow their cells. Shapes, pictures, text boxes, diagrams and equations lie over the cells and work as in Documents and Presentations.
- Several sheets, frozen rows and columns, notes, links, protected sheets, page view, margins, print area, repeated rows, page breaks, headers and footers, printing, PDF.
- 8 ready-made workbooks: empty, household budget, invoice, expense report, loan, task list, weekly planner, grade book.
- Not included in Spreadsheets: pivot tables (they stay in the file unchanged), .xls and .ods files, a password for the whole file, running macros, comments with replies, slicers, shared editing.
- Not included in Documents: tables inside tables, headers and footers that differ from section to section, editing SmartArt from Word, grouping of pictures and charts, macros.
- Checked with Microsoft's Open XML SDK. Not yet opened in Excel, PowerPoint, Word or WPS, and not yet printed on paper.

## What is new in v0.29.0 - Presentations
- Presentations opens and saves PowerPoint files (.pptx). Templates (.potx) and ready-made shows (.ppsx) open as a new presentation; the file itself is not touched.
- 8 designs, each with its layouts. Slides can be added, copied, moved by dragging, hidden and deleted; the slide list is on the left. Slide size and background can be changed.
- The tools of Documents work on slides too: text boxes, over 145 shapes, pictures, charts, diagrams, tables, equations, grouping, lining up. Snap lines help while dragging.
- Transitions (fade, push, wipe, cover, split) and simple animations (appear, fade, fly in, wipe), speaker notes, footer, date and slide numbers.
- Slide show in full screen: F5 from the start, Shift+F5 from the current slide.
- Export to PDF, pictures and text. Find and replace, spelling (word list), recovery copies, tabs and side by side.
- What the program cannot show in a PowerPoint file (video, some rare content) stays in the file unchanged and can be moved and sized.
- New in Documents as well: 18 more shapes (gears, circular arrows, buttons), charts with several lines over columns, turned text in shapes, Enter goes on with a list inside a text box, Arabic and Hebrew words in text boxes in the right order, one font for Chinese, Japanese and Korean.
- Fixed in Documents: while writing in a text box at a zoom other than 100 percent, the words had the size of 100 percent.
- Not included in Presentations: presenter view on a second screen, sound and video playback, .ppt and .odp files, password protection, editing the slide master.
- Not included in Documents: tables inside tables, headers and footers that differ from section to section, editing SmartArt from Word, grouping of pictures and charts, macros. Spreadsheets are not part of this version.
- Not checked in Microsoft PowerPoint, Word or WPS, with a real screen reader, or on a physical printer.
- These notes replace older statements below that say these features are missing.

## What is new in v0.28.0 - Own text engine, text around objects, sections, form fields
- The page is now drawn and edited by the program's own text engine instead of the Windows text control. Editing, printing, preview and PDF use the same line and page breaks.
- Text flows around pictures and shapes while you edit: select the object, then Wrap > Text flows around.
- Layout > Breaks: new section on the next, same, even or odd page. Each section has its own paper size, direction, margins and columns. Join this section with the one before removes a break.
- Table > Repeat heading: the rows down to the cursor are shown again on every page.
- Table > Formula: results are now fields. They follow the table as soon as the cursor leaves the changed cell, or with F9.
- Insert > Form field: text to fill in, tick box, list of choices, date. They are saved as Word content controls; those in existing DOCX files can be filled in too.
- Screen readers can read the text of the page through UI Automation.
- Not included: tables inside tables, headers and footers that differ from section to section, editing SmartArt from Word, grouping of pictures and charts, macros, language packs, Presentations, Spreadsheets.
- Not checked in Microsoft Word or WPS, with a real screen reader, or on a physical printer. Page breaks have not been compared with Word's again.
- These notes replace older statements below that say these features are missing.

## What is new in v0.27.0 - Text boxes, side by side, no flash between tabs
- Insert > Text box: 12 designs, or draw one with the mouse. Write straight into the box; it becomes taller with the text. One click inside places the cursor, a click on the edge selects the box. Words in a box can have their own font, size, colour, bold, alignment and bullets, set on the Home tab.
- Changing tabs no longer flashes. Documents are now pages inside one window; before, each was a window of its own that was hidden and shown.
- View > Side by side shows two documents in one window, each with its own tabs and tools. Drag the line between them. It also fits on small and scaled screens. Scroll together moves both.
- Review > Read aloud reads the selection, or everything from the cursor on, with the voices of Windows and marks the word being read. Nothing is sent over the internet.
- View > Full screen (F11). Table > To text turns a table into ordinary text.
- Fixed: a table inserted from the grid had a black background (also in v0.26.0 and possibly earlier). To repair a table made that way: click in it, then Table > Colour > Whole table > No colour.
- Fixed: the address field of Insert > Link is selected when it opens, and https:// is added when it is missing.
- Not included: text flowing around objects while editing (the setting is kept in the file), repeating table headings, table results that follow later changes, grouping of pictures and charts, editing SmartArt from Word, form fields, macros, language packs, several sections with different layouts created in the app, tables inside tables, Presentations, Spreadsheets.
- Not checked in Microsoft Word or WPS, or on a physical printer.
- These notes replace older statements below that say these features are missing.

## What is new in v0.26.0 - Home tab, equations, drawing, table and text tools
- Home is a tab beside the documents. Switching to it closes nothing; go back by clicking the document's tab, or with Esc, Ctrl+Tab or Ctrl+1-9. The New (+) button works there too.
- Insert > Equation: 12 ready-made equations, or type one on a line, for example x=(-b+-sqrt(b^2-4a c))/(2a). Double-click to change it. Equations are saved as real Word equations, and simple equations in existing DOCX files can be edited. Others stay in the file unchanged and are shown as a label.
- Shapes: draw by hand (last entry under Lines), choose several with Shift+click, group and ungroup, line up and spread out.
- Tables: 21 ready-made styles, sort by column, formulas (SUM, AVERAGE, COUNT, MIN, MAX, PRODUCT and calculations such as A2*B2). A result is plain text and does not follow later changes.
- Text: capital and small letters (Shift+F3), sort paragraphs, date and time, tick boxes, word count, go to page (Ctrl+G), find next (F3), match case, whole words.
- Corrections while typing: common mistakes, sentence capitals, curly quotation marks, signs such as (c) and ->, automatic lists. Ctrl+Z takes back one correction; Review > Corrections switches them off.
- Not included: text flowing around objects while editing (the setting is kept in the file), repeating table headings, grouping of pictures and charts, editing SmartArt from Word, form fields, macros, language packs, several sections with different layouts created in the app, tables inside tables, Presentations, Spreadsheets.
- Not checked in Microsoft Word or WPS, or on a physical printer.
- These notes replace older statements below that say these features are missing.

## What is new in v0.25.0 - Editable shapes, charts, pictures, diagrams and tables
- Insert > Shape: 130 shapes in eight groups. Choose one and draw it on the page. Drag to move, use the round handles to resize, the top handle to rotate and the yellow handles to change its form. Type to put text inside.
- Insert > Chart: 22 chart types with sample data. Inside a table, the chart uses the numbers of the table. Edit data opens a sheet that accepts cells pasted from a spreadsheet. Charts are saved as real Word charts with their data.
- Insert > Diagram: 9 layouts, such as process, cycle and organisation chart. Insert > Text box: 5 designs.
- Selecting something opens its own tab: Shape, Line, Text box, Chart, Picture, Diagram or Table. It has fill, outline, styles, shadow, wrapping, position, order, rotation, exact size and alt text, as far as they apply.
- Pictures: crop, crop to a shape, brightness and contrast, border, shadow, replace, reset, save as picture.
- Tables: merge and split cells, cell colour, borders, vertical alignment, even or exact widths. Tables with merged cells from other programs can now be edited.
- Shapes, charts and pictures in existing DOCX files open as editable objects where the editor understands them.
- Not included: text flowing around objects while editing (the setting is kept in the file), equations, editing SmartArt from Word, form fields, macros, language packs, several sections with different layouts created in the app, Presentations, Spreadsheets.
- Not checked in Microsoft Word or WPS, or on a physical printer.
- These notes replace older statements below that say these features are missing.

## What is new in v0.24.0 - Real pages, document tabs, new interface
- Editing shows separate sheets. Page break starts a new sheet immediately, and page breaks inside imported DOCX files are now honoured. View > Two pages shows sheets side by side.
- Documents open as tabs in one window. Ctrl+N or Ctrl+T new, Ctrl+W close, Ctrl+Tab next, Ctrl+1-9 pick. Drag a tab out, or View > Move to new window, to separate it; drop the window on another tab row, or View > Bring windows together, to join. View > Side by side shows two.
- New start screen, toolbar, File screen, template gallery and dark theme. Menu entries that did nothing were removed.
- New: page columns (whole document), charts from a table (inserted as pictures), text boxes, envelopes and labels, accept or reject one tracked change at a time, text to table, paste a picture, PDF bookmarks from headings.
- Not included: forms, mail accounts, language packs, macros, updating charts, several sections with different layouts created in the app, deleted tracked text shown inline, Presentations, Spreadsheets.
- Not checked in Microsoft Word or WPS, or on a physical printer. Page starts can differ from Word.
- These notes replace older statements below that say these features are missing.

## What is new in v0.23.0 - Track changes, searchable PDF, Strict DOCX
- Review > Track changes (Ctrl+Shift+E) records typing, deletions and formatting as real DOCX revisions on save. Accept all / Reject all also work on changes made by others. Deleted text is hidden, not shown struck through, and there is no change-by-change review. Page setup, header and table column changes are not recorded. The recorded author name is "Rust Office".
- PDF export contains real text with embedded fonts, so it can be searched and copied. Pictures, borders and watermarks are a 200 dpi background. No bookmarks, passwords, tags or PDF/A. Punctuation beside Arabic can be copied in a different order.
- Printing uses up to 300 dpi instead of screen resolution. Not checked on a physical printer.
- Strict Open XML DOCX files open. Saving converts them to the standard Word format, and the status bar says so.
- New: format painter, keep with next / keep lines together, blank page, symbols, numbered captions (plain numbers, not updating fields).
- These notes replace older statements below that say these features are missing.

## What is new in v0.22.0 - Source-preserving DOCX
- Opening and saving a DOCX keeps styles, themes, lists, sections, fields and other content the editor does not understand. Such content is shown as ⟦labels⟧; deleting a label deletes the object.
- Documents with merged tables, text boxes, tracked changes and complex headers now open.
- Saving and recovery copies are much faster in long documents. Not yet checked in Microsoft Word or WPS.

## What is new in v0.21.1 - Writer source comparison
- Preserve independent authored/inherited complex-script size (w:szCs) through the supported DOCX model and native font metadata ledger. Native rendering of distinct complex-script sizes is not yet implemented. See WRITER-COMPONENT-COMPARISON.md and writer-comparison-tests.txt; Stage 1a remains open.

## What is new in v0.20.0 - Authored fonts and bounded reflow
- DOCX model retains independent explicit Latin ascii/high-ANSI hAnsi, East Asian eastAsia and complex-script cs font assignments. Native projection uses selected explicit script fonts for pilot Latin/Tamil/Arabic/East Asian ranges; renderer substitution is separated from the authored logical map. The prior genuine Word and WPS fixture strict supported-formatting gate now passes.
- Open/edit/save/reopen test changes English, Tamil and Arabic text, checks all four explicit font attributes in DOCX XML and decoded model. Font map is a staged logical ledger, not a complete OOXML formatting, language/theme or native undo engine. Ambiguous text mapping or font-format undo after explicit font change refuses DOCX extraction rather than silently assigning fallback. Save prior copies. Raw RTF/TXT lacks the original DOCX font metadata; no full theme or style preservation, RTL/IME or accessibility certification.
- Optimized reflow only after a simple text edit within one explicit hard-page-break segment, same geometry and no table/paragraph/object boundary changes. Cache invalidated for editor formatting commands and geometry changes; unsafe cases use complete pagination. 120-page, 183,799 UTF-16 benchmark verifies fast map equals full recomputation; first optimized run 21 ms for edit + reflow, cold full measurement about 10 s. General large-document performance still incomplete.
- Cross-page logical selection, replacement, deletion, insertion and undo tests pass; visual multi-page typing is not implemented. Stage 1a remains open, Stage 1b not started.
- Layout-Fixtures includes a new synthetic multilingual DOCX and native raster PDF (eight pages) plus page-start report for future visual Word/WPS comparison. Actual external visual verification not run. Existing external roundtrip documents were tested read-only.
- See revised roadmap and cumulative log for exact acceptance outcomes.
## What is new in v0.19.0 - Layout foundation (Stage 1a, partial)
- Original Rust page-flow module validates complete, contiguous measured UTF-16 spans; rejects split grapheme clusters, invalid/no-progress measurement, invalid forced breaks and excessive page counts. RichEdit remains the native shaping/measurement provider.
- Text edits schedule a 180 ms deferred reflow; selection and scroll restored during page-break scanning. Page map remains physical geometry independent of zoom. Pagination for printing/export must be complete.
- Page preview is now a continuously scrollable multi-page canvas with a gap between physical pages, rendering only visible pages. Use mouse wheel, Prev/Next and Zoom. Editing itself is still a single continuous RichEdit surface; true multi-page editing is not shipped.
- Unicode logical offsets preserve grapheme boundaries across Tamil, Arabic combining marks, emoji and mixed text fixtures; no complete bidi/shaping/IME or screen-reader certification. See DOCUMENTS-ROADMAP.md for future architecture and every stage's pass/fail gate.
- 59 offline serial test functions returned success, including the real earlier Word/WPS fixture structural checks (with OFFICE_LAYOUT_FIXTURES set). One paragraph in each fixture changes font from authored Arial to native fallback Nirmala UI in complex-script text; strict native formatting fidelity gate explicitly fails (exit 101). No fresh Word/WPS conversion or visual comparison was conducted; external automation probes remain optional. 
- Cloud is a separate project track, macros last and disabled by default; File menu follow-up tracked as independent UI task. No upstream office source copied.
## What is new in v0.18.0 - Conversion, protection and sharing
- File > Import or Open: native ODT basic paragraphs, headings, runs, alignment, font, size, colour, bold/italic/underline. Unsupported blocks/inline structures are rejected; other style properties or layout may not be retained. File > Export > OpenDocument saves a basic ODT copy; advanced features are refused. Keep DOCX originals.
- Legacy DOC/PDF import and DOC export (File > Import) use an optional installed Microsoft Word automation adapter, with explicit confirmation, no macros or link updates, read-only source and a separate temporary output. Close Word first. No Word bundled; conversion integration was not verified successfully (COM access denied on the test host). Scanned PDFs, complex layout and standard encrypted DOCX not supported. Existing native measured PDF export remains available.
- File > Info & protect > Save encrypted document: creates a .rosx file (custom Rust Office container, not standard Office encryption). AES-256-GCM with Argon2id, random salt/nonce and authenticated header. Use a strong password, minimum 12 characters; no reset or recovery. File > Open or Import > Unlock reopens in memory. Save asks for an encrypted filename and password again; imported original is protected. Plaintext autosave/recovery is disabled for an encrypted editing session; explicit plaintext exports/printing are warned. Original plaintext documents and any other copies remain on disk. This does not protect memory, clipboard, screenshots, pagefile, previous copies or other applications; no independent security audit.
- File > Share a copy > Create email draft: saves a local EML with one DOCX or encrypted ROSX attachment (25 MB input cap), no account access/sending/recipients. Open in a compatible mail client and send yourself; client behavior unverified.
- Connect synced folder: select an existing local folder managed by OneDrive, Google Drive Desktop, Dropbox or another provider. Up to eight remembered paths and 99 nonrecursive shared entries. Shared with me refreshes when selected. Publish creates a new file in the chosen folder after confirmation; encrypted source requires an attachment/copy password. Disconnect removes only the folder reference. Provider login, permissions, sync and invitations remain external; no direct cloud APIs, conflict merging, team auth, Supabase integration or live co-editing. No file upload by the editor itself.
- Offline tests include basic ODT round trip, encrypted DOCX decrypt/parse, wrong password and tamper detection, exact MIME attachment, native File menu and shared folder enumeration. Dialogs, real mail client behavior and actual provider sync not manually validated.
- Historic sections below record the previous releases, not current limitations.
## What is new in v0.17.0 - File workspace
- Click File to open the anchored two-column native panel. It follows the current dark/light theme, has original line icons, grouped commands, an active blue File tab, four template shortcuts and a link to the full gallery. Click File again, press Esc, or click outside to close.
- Recent shows supported local documents from the suite's 99-entry history. Search by filename or full folder path; displayed dates are filesystem modification dates in UTC, not last-opened timestamps. Star/unstar a document for the persistent local Favourites list. Shared with me is an honest empty state until a collaboration service is implemented.
- New document, Open, Save, Save as, Templates, Recover, PDF, Print and Back to suite retain their existing actions. Import opens DOCX, RTF and TXT; legacy DOC, ODT and PDF import/conversion remain unsupported.
- Export creates a separate copy as DOCX, PDF, TXT, RTF, HTML or current measured page PNG; DOCX/TXT/RTF/HTML/PNG don't change the active file path. Other formats can omit document features; ODT export not supported.
- Share a copy exports a separate DOCX for the user to send manually. No email or sharing account is connected. Info displays path, file size, word and character counts and unsaved status. Password encryption is not implemented.
- Close document prompts for unsaved changes, clears the document, and stays in the File panel. Options toggles theme and rulers and resets zoom for the current window. Help lists shortcuts and version. Options are window-session settings, not a persistent global settings system.
- 49 offline serial tests passed, including native search/star/open/close, template use, options, copy exports and no overlapping hit areas across all seven File pages at 1120x600, 1220x850 and 1600x850 both themes. File panel renders inspected using sample paths, not invented live history. Standalone manual UI and external Office fidelity remain unverified.

## What is new in v0.16.0 - References, Review and Mailings
- Insert > Shapes: rectangle, oval, triangle, diamond and arrow in six colours. Generated original transparent PNG pictures; use Picture to resize. Not editable vector objects.
- Insert > Table: insert/delete columns and distribute evenly for rectangular tables. This validates reconstructed native content and formatting before replacing the document; clears native undo history after confirmation. Save a backup first. Nested/merged cells remain unsupported.
- References > Foot / endnote: insert an editable marker. Replace the selected note text and keep the marker together in one uniform formatting run (no nested markers or embedded links). On DOCX save, the marker becomes a genuine footnote/endnote part and reference. Reopen in this editor to edit the marker again. Native PDF/preview shows the inline marker, not a bottom-of-page note. External complex notes are not supported.
- References > Citation text: author-date and bibliography text templates, not a source database, citation fields or automatic bibliography.
- Review > Point comment: editable marker that becomes a DOCX point comment, not a range-anchored or threaded comment. Compare versions exports a separate DOCX with genuine insertion/deletion revisions for corresponding uniformly formatted paragraphs with identical layout. Live revision tracking, in-app acceptance/rejection and importing tracked/ranged review documents are not supported. Incoming revisions and ranged comments are refused to protect the original.
- Review > Spelling: Windows installed English (AU/UK/US) spell checker, first 20,000 UTF-16 units, up to 50 issues and five suggestions. Individual edits are opt-in. Dictionary availability depends on Windows. Writing checks flag repeated words and repeated spaces; not a full grammar engine.
- Layout > Watermark: Draft, Confidential, Sample, Do Not Copy or remove. Pale diagonal watermark in measured preview/PDF/print rendering and VML header markup in DOCX. External watermark rendering and compatibility are not certified.
- Mailings > Mail merge: type {{Column Name}} in a uniformly formatted paragraph, table cell, header or footer. Select UTF-8 CSV with a header row and up to 100 records. Confirm a fresh folder beside the CSV; one DOCX per row. No source overwrites, emailing, database connections or automatic sending.
- 48 offline serial tests passed; proofing used the installed Windows English dictionary. Native preview and integration tests exercised column edits, shapes, note/watermark round trip and mail merge. No independent live manual or Microsoft Word/WPS compatibility certification.
- True paginated editing is still an unfinished engine milestone; preview and continuous edit remain separate. The new tools are incremental features, not complete Word-equivalent functionality.

## What is new in v0.15.0 - rulers, styles and page navigation
- Drag blue horizontal and vertical ruler margin handles in 1/8-inch increments; release to commit. Validated margins save to DOCX. View > Ruler toggles both rulers. Vertical editing ruler tracks first-page geometry; preview tracks the measured page.
- Home > more styles or View > Styles opens eleven reusable presets. Capture uniform formatting into an existing preset or reset it. Local profile overrides persist across sessions; these are not document-level named styles and do not update old text automatically. Title selection is inferred by size.
- Previous/Next navigates measured editable text ranges for documents up to 15,000 characters. Preview opens at the caret page; Edit this page returns to the selected page start in continuous editing. True separate editable pages remain unimplemented.
- All 41 offline tests passed; 30 templates retained. Live manual use and external render fidelity remain unverified.

## Previous release v0.14.0 - redesigned document workspace
- Original four-tab ribbon (Home, Insert, Layout, View). File opens a compact menu for new/open/save/save as/templates/recovery/PDF/print/return to suite. Save, Undo and Redo are quiet title-bar icons. Font and size are compact selectors; original line icons, grouped controls, faint dividers and tinted active states replace the long row of text buttons. Hover a tool for its description in the status bar.
- Home style gallery exposes Normal, Title, Heading 1 and Heading 2 directly; the more-styles control retains all nine heading levels. Title is a decorative style; its visual selection is inferred from font size rather than persistent identity. Insert, Layout and View group existing actions, including header/footer, links, contents, paper setup, outline and page preview.
- Horizontal inch ruler marks the physical pages and shades both margin areas; View > Ruler toggles it. The blue markers are read-only; use Layout > Page setup to change margins. No vertical ruler or draggable markers yet.
- Actual native text zoom and coupled paper geometry, default 120% where space allows. Use bottom minus/plus, the percentage menu (Fit, 50/75/100/120/150/200%) or Ctrl+mouse wheel. Width is capped by the available workspace, and the displayed zoom is the effective value. Preview uses separate fit-page and zoom state, clipped vertical scrolling and actual page navigation.
- The status bar shows word/character counts and measured page information (also in editing mode for documents up to 15,000 characters; larger documents show it in preview). Continuous editing remains distinct from measured page preview, not true multi-page canvas editing.
- Empty new native documents explicitly start with Calibri 12 pt, no longer falling back to the OS's 9.5 pt. Existing files retain their own formatting.
- All 39 offline automated tests passed, including native typing, zoom, unchanged document data/page measure for a sample, style application, ruler toggle, and nonoverlapping tab hit areas across light/dark themes and 1120/1220/1600 logical-pixel widths. Rendered native offscreen previews were inspected; separate live manual use and external Word/WPS rendering remain unverified.

## Previous v0.13.0 improvements
- Link toolbar (Ctrl+K): select one line or place the caret, enter an optional descriptive label and HTTP(S) address, then Insert link. The document contains the label followed by a visible blue underlined URL. The visible, whitespace-delimited URL is recognised as a clickable link in DOCX and HTML exports; styled URL fragments and punctuation can affect token recognition. RTF/TXT and raster PDF retain the visible text, not active link metadata.
- Open URL in the link panel asks for confirmation before using the default browser. No automatic browsing on import. Only supported ASCII HTTP(S) addresses are accepted, with a maximum of 255 characters for the panel. File, executable, credential-bearing and script schemes are not supported.
- Imported simple DOCX web hyperlinks preserve their target by expanding friendly labels into visible label + URL text in the editor. Complex fields, internal hyperlink targets, linked images and other reference types are not fully supported. RTF with fields is refused to avoid exposing hidden field instructions. This is deliberately not an exact named-link or live field implementation.
- Semantic body headings generate standard Word bookmark start/end markers and HTML anchor IDs. Names are derived from paragraph position (OfficeHeading_N); they regenerate on save and are not a user-managed bookmark editor. The existing Outline still provides in-app section navigation.
- 38 offline automated tests passed. The native link toolbar commands, visible text, DOCX relationship and hyperlink markup, HTML anchors, heading bookmark markers and document reopen were tested. The native window layout was rendered offscreen; independent standalone launch, physical printer output, external browser launch and Word/WPS interoperability were not verified.

## Previous v0.12.0 improvements
- Text style now supports Normal, decorative Title and nine semantic heading levels. DOCX writes named heading styles and outline levels; supported imported outline levels and inherited heading styles are retained. RTF carries heading styles into the native editor and HTML uses heading elements (levels 7–9 simplify to h6). Arbitrary named styles are not fully preserved.
- Outline sidebar: filter document headings, jump to their positions, or browse the heading list. It scans up to 20,000 body paragraphs and 1,000 headings; headings inside tables are excluded. Existing 30 templates now include semantic section headings.
- Insert contents creates an editable contents snapshot at the start of the document, using up to 100 headings and measured page references. It verifies the final references on a hidden native editor before insertion. Long labels are shortened, and insertion is refused if the first body item is a table, if an existing generated contents prefix is detected, or if the measured layout is unstable. This is not a live TOC field or automatic refresh: remove the old contents and regenerate after edits. Contents-Example.docx demonstrates the result.
- No claims of full Word or WPS fidelity, external rendering certification, or physical printer verification. True paginated editing, footnotes, citations, bookmarks, watermarks, shapes, columns and other advanced features remain pending.

## Previous v0.11.0 improvements
- Header/footer toolbar: enter a single-line header and footer (up to 200 UTF-16 characters), select left/centre/right alignment independently, choose no numbering, Page X, or Page X of Y, and click Apply. Cancel discards unapplied changes. Apply opens measured page preview. Header and footer repeat throughout a single section; longer lines may be ellipsised in preview.
- DOCX saves real header/footer parts and relationships with PAGE and NUMPAGES fields, not static body text. Basic supported plain text and page-number fields are imported; rich formatting is simplified. Different first/odd/even headers, field formats, header images/tables, multiple sections with different headers and arbitrary page-number starting values remain unsupported.
- Page setup now offers 10 paper/orientation combinations: A3, A4, A5, US Letter and US Legal, plus normal/narrow/wide/moderate and asymmetric binding margin presets. Margins may expand to accommodate a header/footer or border. Binding is a fixed wide-left preset, not alternating mirrored margins.
- Toggle a simple page border in Page setup. Border is a real DOCX section property and is rendered on each measured page. Imported complex border styles are simplified to a single rectangular line.
- Page decorations draw in preview, PDF and printer raster rendering. The continuous editing view does not render headers and footers inline. Physical print submission remains untested. HTML exports header/footer text once, not pagination; saving decorated documents as RTF/TXT is blocked to avoid losing decorations. Use DOCX.
- 35 automated tests passed, including real native editor Apply/Cancel, DOCX and recovery round-trip, template loading, blank reset, two-page raster output, different page-number pixels and border rendering. Poppler confirmed two A4 pages; both rendered pages were visually inspected.

## Previous v0.10.0 improvements
- Picture: insert a local inline PNG at the caret, select one picture and use the Picture menu to resize to 25/50/75/100% of the text width while retaining aspect ratio. Delete using the normal selection/Delete key; native undo works. Embedded PNG media, inline DrawingML and relationships persist in DOCX. Also supported in HTML data-URI export and compatible RTF. Limits: 32 pictures, max 2 MiB each, 6 MiB total, max 4096x4096 pixels. Native RichEdit may recompress PNG. Unsupported JPEG, legacy/floating drawings, shapes and other objects are rejected on supported import paths instead of claiming full fidelity. No image crop, text wrapping, floating positioning, alt-text editor or JPEG import yet.
- Effects: four highlight colours, remove highlight, superscript, subscript, normal baseline, clear character formatting. DOCX and RTF preserve supported effects; imports common Word highlight colours, exports custom run shading. HTML exports corresponding appearance.
- Indent: increase/decrease left or right indent, first line, hanging, reset. Supported direct/inherited indents persist through DOCX/RTF/native editing; standard list indentation remains implicit.
- Table: additional insert dimensions and context-sensitive menu when cursor is inside a cell. Insert row above/below, delete row with confirmation, native undo. Inserting after a final row can leave an extra blank paragraph. Column editing, merges, advanced cell styles and nested tables remain pending.
- 34 automated tests passed, including real inline PNG insertion, resize, undo, DOCX/RTF/HTML handling, table row operations and mixed effects/indent round trip. Picture-Example.docx is a synthetic image test fixture with a black square. No full external Office fidelity certification.

## Previous v0.9.0 improvements
- Templates gallery: 30 original, editable offline document templates across Business, Personal, Academic, Finance and Planning. Search and filter, browse pages, create a new unsaved copy. The package also includes all 30 as DOCX files.
- Save as template saves a separate reusable DOCX copy in a file dialog initially pointing to %LOCALAPPDATA%\RustOfficeSuite\Templates. Open template accepts compatible DOCX and DOTX files through the supported WordprocessingML subset. It never edits the original in place. Custom templates are accessed through the dialog, not indexed in the gallery; no favourites, OTT import, macro processing or native DOTX export yet.
- Added strikethrough (abc) to the formatting toolbar, preserved in DOCX and RTF, plus expanded font, size and colour presets. Font availability depends on installed fonts.
- Save As HTML exports a standalone, escaped offline web page including the supported text, list and table content. It is an export copy; the editing document remains open and must still be saved separately. HTML import, precise print layout and exact fonts are not supported.
- 30 automated tests passed, including all 30 template DOCX round trips, native invoice table and strikethrough editing, template search and HTML escaping.

## Previous v0.8.0 improvements
- List toolbar: single-level bullets, decimal numbering and remove list. Basic list types persist in DOCX via a real numbering part and relationships. Advanced multi-level lists, custom formats, start/restart values, independent list identities, numbering inherited from named styles and custom indentation are not preserved.
- Export PDF: measured, screen-DPI raster pages in a compressed PDF with correct paper size, margins and explicit page breaks. Text is not selectable/searchable and is not vector quality. Limited to 200 complete pages / 100 MiB. Example.pdf is a synthetic two-page output.
- Print: native Windows printer dialog, submits screen-resolution raster pages to the selected printer, scaled to fit its printable area. Ctrl+P opens the dialog. Choose paper/landscape orientation in printer settings. Physical printer submission not tested.
- Document recovery: every 30 seconds while dirty, writes an atomic local DOCX recovery copy under %LOCALAPPDATA%\RustOfficeSuite\Recovery. Recover opens the snapshot through a file dialog; Save As to a normal document. Successful save or deliberate discard removes the current session's snapshot. Prior crashed-session snapshots are kept until manually removed. Recovery covers only the supported DOCX model, is not encrypted, and is not a substitute for saving. A crash before a snapshot may lose recent changes.
- 26 tests passed, including PDF xref, actual two-page export, recovery creation/update/removal, list import/native editing/export round trip, and previous coverage. Independently rendered both PDF pages.

## Previous v0.7.0 improvements
- Real editable tables: choose Table in the toolbar (2x2 to 5x4 presets), then click a cell and type. Supports multi-paragraph cells, text formatting and cell widths in the basic DOCX import/export model. Table-Example.docx is an original synthetic example.
- Page break toggles "start this paragraph on a new page." Page preview splits at these boundaries; the property is preserved in DOCX. Use this for body paragraphs, not table cells.
- Nested and merged tables are explicitly rejected on DOCX import; complex table styles, cell merges, exact borders/shading, table nesting, separate adjacent table identity and variable row grid fidelity are not supported. Basic borders are generated for supported tables. RTF may preserve more native formatting; imported originals remain protected.
- 23 automated tests including table insertion, editing, round-trip, and explicit page break tests.

## Previous v0.6.1 improvements
- DOCX import now resolves supported appearance from document defaults, named paragraph and character styles and their parent chains, with direct formatting applied last. Named styles still flatten to direct formatting on save; theme fonts and full style fidelity are not implemented.
- LibreOffice has been added as a separate source reference; see LIBREOFFICE-REFERENCE-REPORT.md.

## What's working
- Approved launcher with light/dark theme and up to 99 recent files.
- Native rich text editing, New/Open/Save/Save As, clipboard, undo/redo, font family and size, bold/italic/underline, alignment and text colour.
- Text style presets: Normal, Title, Heading 1–3 (direct visual formatting, not semantic named DOCX styles). Paragraph spacing and 1, 1.15, 1.5 and 2 line spacing.
- Page setup: A4 and US Letter, portrait or landscape, normal/narrow/wide margins. Page setup and supported paragraph spacing persist in DOCX.
- Page preview measures text against physical page dimensions and margins through Windows RichEdit. Browse measured pages with previous/next. This is a screen-based preview, not physical printing or PDF export.
- Find, Replace and Replace All, case-insensitive, with Ctrl+F/Ctrl+H. Replace All processes up to 20,000 matches per operation.
- DOCX, RTF and UTF-8/UTF-16 TXT import/export. Originals are protected: first save is Save As with a different path. TXT drops formatting; page setup is supported in DOCX, not RTF/TXT.
- Example.docx is a synthetic document generated by the Rust writer.

## Limits
This remains an early Windows-native editor. Editing is continuous; preview is paginated, capped at 1,000 pages. No searchable/vector PDF, semantic styles, advanced multi-level lists, advanced table formatting, images, headers/footers, multiple sections, advanced OOXML preservation, full autosave/version history or collaboration yet. Fixed/exact line-spacing rules are simplified. Imported documents may lose features not represented in the model. External compatibility with Word/WPS/ONLYOFFICE is not certified. Use disposable copies for testing.

## Source
Native Rust/Win32 UI and Windows RichEdit, Rust ZIP/XML document model. The prior ONLYOFFICE and LibreOffice research baselines are untouched and not linked in this build. Windows fonts are used for the interface.

Build on Windows with cargo test --locked and cargo build --release --locked.




## v0.21.0 - shared editor dropdowns
All editor choice menus now use a single custom Win32 themed popup. Light/dark theme follows the editor. Colour palette: 13 supported text colours; highlight: four swatches and No highlight; separate text-position segment with active superscript/subscript/normal, plus Clear character formatting; list gallery previews bullets, decimal numbering and no list. These preserve the existing command indices and document format support, not new list types. Generic font, size, spacing, indent, page setup, zoom, review, table and other choices use the same surface, with keyboard selection, scrolling and type-ahead. F4 opens a keyboard formatting chooser, then arrows/Tab/Home/End/PageUp/PageDown, Enter/Space or Escape. System file dialogs and the existing File overlay are not replaced. Screen-reader accessibility of the custom popup and interactive desktop-scale focus/capture testing are not certified. Stage 1a architecture remains under review; no layout engine or cloud changes.
