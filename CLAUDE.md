# OpenStage Package Doctor

A small standalone tool in the OpenStage suite. It opens any course package (SCORM 1.2, SCORM 2004, xAPI, cmi5)
without its source file, checks whether it will run, and in later versions plays it with a tracking log and repairs
it. It brings new people into the suite through OpenStage Hub. Apache 2.0.

The build order is the **OpenStage Package Doctor Development List** (November 15, 2026), copied into `ROADMAP.md`.
Anything not on `ROADMAP.md` is agreed with the user first.

## Layout

- `core/`: TypeScript, run directly by Node (22.18 or later, type stripping), bundled into the window by esbuild.
  Reading the zip (`zip.ts`), XML (`xml.ts`), the three manifests (`scorm.ts`, `cmi5.ts`), links (`links.ts`), putting
  it together (`open.ts`), the text report (`report.ts`) and the command line (`cli.ts`). Every finding's words are in
  `findings.ts`. The test player's parts are in `core/src/play/`: the stand-in SCORM 1.2 and 2004 LMSs (`scorm12.ts`,
  `scorm2004.ts`), the stand-in LRS (`lrs.ts`), cmi5's launch and rules (`cmi5.ts`), and the sitting that serves the
  files and keeps the log (`session.ts`). They are as strict as the standards, so a value one LMS accepts and another
  refuses shows as refused, with the reason. Writing a new package is `write.ts` (files not changed are copied exactly
  as stored); `media/shrink.ts` chooses what to make smaller and `media/wav.ts` does WAV sound. Translation is
  `translate/`: `inline.ts` and `xliff.ts` are OpenStage Author's XLIFF 1.2 form (its `tools/xliff.py`), ported to
  TypeScript so both programs write the same thing; `extract.ts` finds the words in any package's pages, captions and
  manifest and rebuilds each file byte for byte except the words (in its own encoding); `docx.ts` is the translation
  table (.docx); `apply.ts` puts a translation back. Wrapping a PDF, a video or a folder is `wrap/`: `manifests.ts`
  (adapted from Author's manifest writers, without schemaLocation), `runtime.ts` (the tracking script that goes into
  the package, plain JavaScript) and `wrap.ts` (the start page and the zip). The tests run the tracking script against
  the test player's stand-in LMS and LRS (`test/wrap.test.ts`), so what Package Doctor writes is held to the rules it
  checks others by.
- `app/`: the Tauri program. `src/main.ts` draws the main window (the report, Change the package, Make a course
  package); `src/changes.ts` is Change the package and `src/shrink.ts` makes pictures and MP4 video smaller with the
  browser's own codecs (WebCodecs), reading MP4 with mp4box.js and writing it with mp4-muxer. No ffmpeg: it is LGPL
  or GPL. `src/wrap-view.ts` is Make a course package. Saving uses the window's Save As box (`showSaveFilePicker`);
  WebView2 will not save into system folders such as AppData.
- **The test player is a window of its own**, because a course runs its own code (security review, November 2026).
  The main window hands the package over (`src/player-link.ts`, the `open_player` command) and nothing comes back.
  The Rust side (`src-tauri/src/player.rs`) opens a window labelled `player-<token>` at
  `https://pdplayer.<token>.localhost/player.html`, a new address for every play, in a private profile. It is in no
  capability, and its address is not one Tauri counts as the program's own, so it may call no command. Its page
  (`web/player.html`, `src/player-main.ts`, `src/player.ts`) holds the stand-in LMS and the log; it asks `player.rs`
  for the package once (`GET /package`), for the accessibility check (`POST /check`) and to close (`POST /close`),
  and only that window may. A course can reach the player's page, as SCORM needs (`window.API` in the window above
  it), and nothing beyond it. `src/player-sw.ts` is a service worker (scope `/play/`) that hands each request the
  course makes to the player's page over a BroadcastChannel; the page answers from the zip. It is https, as an LMS
  is: a course may send to an LRS only at an https address. A browser blocks http content on an https page before
  the worker sees it, so each course page carries a report-only content policy (`core/src/play/session.ts`) and the
  log lists what it asked for over http. In the browser preview (`npm run preview`) the player opens in a tab and
  the package goes over a BroadcastChannel; that tab is not kept apart.
- The Rust side (`src-tauri/`) has two commands, `check_accessibility` (`src-tauri/src/a11y.rs`) and `open_player`.
  `build.rs` lists them, so each needs a permission, and only the main window's capability
  (`capabilities/default.json`) grants them, with the few core permissions the window uses. The main window's content
  policy (`tauri.conf.json`) names its own files only. `check_accessibility`: the page sends the package's pages,
  style sheets and documents in one message (`src/a11y.ts`, `packMessage`; `src/message.ts` is the form every message
  takes), and it runs the suite's engine, `openstage-a11y` at tag `a11y-v0.1.0`, on them in memory with the engine's
  public parts (its own folder check reads only from disk). The test player's "Check this page's accessibility" sends
  the page as it is now, without its scripts, through `POST /check`. `cargo test` in `src-tauri` tests both; RUN
  TESTS.bat runs it too.
- `tools/`: `build-installer.mjs` makes the release's installer (`--sign` signs it, only from the tagged commit;
  `--program` builds only the program, which `OPEN PACKAGE DOCTOR.bat` uses) and `sign_windows.py` is the suite's
  shared signing script, unchanged. It builds the web side itself, with the Node.js running it, and keeps this
  computer's folder names out of the program. `docs/releasing.md` is how a release is made.
- `branding/OpenStage_Package_Doctor.svg` is the program's icon (the author's, November 17, 2026). `app/web/logo.svg`
  is a copy of it, and `app/src-tauri/icons/` is made from it with `npx tauri icon` (then delete the android and ios
  folders it adds).
- `docs/checks.md` is generated from `core/src/findings.ts` (`npm run docs` in `core/`); a test fails when it is stale.

## Rules

- **Package Doctor reads; it does not change a package** until the items that repair one (compression, file
  replacement, translation). Even then it writes a new zip and never overwrites the one that was opened.
- **Warn, never block.** No finding stops anything; the person decides. This is the suite's settled rule for
  accessibility (C2) and holds here for every check.
- **Severity is honest.** A *problem* is something an LMS is likely to refuse, or that stops the course opening or
  tracking. A missing picture is a *warning*, not a problem. Say what was not checked (the report's "Not checked").
- **Plain words.** Every finding has a title, what was found in this package, where, and what to do. No jargon a
  faculty member would need to look up, but the manifest's own names are given where they help someone fix it.
- **Wording**: no tool is described as an alternative to a named product or compared with one. LMS names may be used.
  Other products (authoring programs, office programs) are named only in a list of several given as examples, such as
  "Storyline, Rise and Captivate"; one product alone is said generically, by kind or file type ("a translation table
  (.docx)", "a presentation (.pptx)"). The author's rule, 2026-11-27.
- **AI stays optional.** Nothing here needs a model.
- **Accessibility of the window itself**: everything works by keyboard and with a screen reader, focus is always
  visible, states are words and never colour alone, the report is navigable by headings. The suite's look is
  `app/src/openstage-ui.css` (a copy of the master in OpenStage Author's `design/`); Package Doctor's own colours are in
  `app/src/app.css`, and `app/src/colors.test.ts` measures their contrast.
- **Tests**: every check has a test that builds the package it is about (`core/test/helpers.ts` makes zips, broken ones
  included). No binary fixtures, and never a real person's course in the repository (`samples/` is ignored).
- **A course never reaches the program.** Whatever runs a package's own code stays in the test player's window, with
  no capability and an address of its own. Never put a course's pages, or the stand-in LMS, in the main window, and
  never add the player's windows to a capability.
- **Licences**: permissive dependencies only (MIT, BSD, Apache 2.0, ISC). No GPL or AGPL code, linked or copied.
  Record what is adopted in `NOTICE`.

## Commits and releases (the author's standing rules, 2026-11-17)

These hold for every commit, tag and release in this repository, and override any default a tool brings.

- **Who commits.** Every commit is authored and committed as
  `jasonswrench-beep <324576087+jasonswrench-beep@users.noreply.github.com>`. It is set in this repository's own git
  config (`git config --local user.name` and `user.email`). Before every commit, check it with
  `git config user.name` and `git config user.email`, and do not commit if either is anything else.
- **No attribution lines.** No `Co-Authored-By:` line and no "Generated with Claude Code" line, ever: not in a commit
  message, a tag's message, a pull request or a release note.
- **A release is built from a tagged commit.** Before building an installer (`npx tauri build` in `app/`, which makes
  the NSIS installer), commit everything (`git status` shows nothing to commit and nothing untracked), tag that commit
  (`v` and the version, such as `v0.6.0`, the version in `tauri.conf.json`), and build from it, so each release tag
  points at the exact commit the build came from. `npx tauri build --no-bundle`, which `OPEN PACKAGE DOCTOR.bat` and
  testing use, makes no installer and needs no tag.
- **Signing.** Never sign an installer whose commit is not tagged: before signing, `git describe --exact-match --tags
  HEAD` must print the release tag and `git status --porcelain` must print nothing. If either fails, do not sign.
- **A build that changes after tagging** gets a new commit. A tag that was never pushed may move to it; a pushed tag
  never moves, so the build takes a new version and a new tag.
- **Pushed commits are not rewritten** to remove an attribution line; a slip is amended before it is pushed.
- **Before these rules.** The eight commits from `2a3b34f` to `21f8353` (2026-11-17) carry a
  `Co-Authored-By: Claude Opus 5.5` line; their identity is right. No tag and no installer existed then.

## Shared pieces (openstage-core)

- C2, the accessibility rule engine (`openstage-a11y`, tag `a11y-v0.1.0`), is used for item 5, unchanged. Its status
  words and report are A11Y-1 section 4; Package Doctor shows them as they are and never turns them into its own
  problem, warning and note. A change to the rules is made in openstage-core.
- C6, the translation layer, is used for item 6 by borrowing Author's form of XLIFF (the author's choice,
  2026-11-17), not by sharing code: it is still inside Author (Python) and OpenExplainer (TypeScript, a different form
  of inline tags), and not scheduled for the core. When C6 moves to openstage-core, `core/src/translate/inline.ts`
  and `xliff.ts` are what move, and Package Doctor uses the core's copy. CORE-REQUESTS.md says so.
- A format or rule change that another tool shares is made in openstage-core first.

## Names OpenStage Hub expects

Hub's catalog (`brands/openstage/apps.json`) lists this program as repository
`jasonswrench-beep/openstage-package-doctor`, program file `openstage-package-doctor.exe`, the NSIS quiet switch
`/P`, signer "Jason Wrench". All of them match: the repository was renamed from `openstage-pd` to
`openstage-package-doctor` on 2026-11-17, and the program file and switch are set in `app/src-tauri/tauri.conf.json`.
Hub can list it once there is a signed release on GitHub with the installer (`npx tauri build` in `app/`).
