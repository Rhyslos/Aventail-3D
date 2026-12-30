# 0366. The user guide for everyone: one page at a time as a choice, and checked in a browser

- **Status:** Accepted
- **Date:** 2026-12-30

## Problem

The accessibility review (December 2026) found that the user guide couldn't be used without a mouse or without sight. Links and search moved the page but not the keyboard, search said nothing to a screen reader, and every heading was read with "Link to this section" after it.

Most of it is plain mending. Two things needed deciding:

- **The whole manual is one page** (decision 0297): 220,000 words. Some people find that too much at once, screen readers read all of it in first, and printing it takes over 700 sheets.
- **Where the keyboard goes can't be seen in the text of a page.** Only a browser can tell, and no check opened the guide in one.

## Options

For the one page:

1. **Leave it.** Nothing changes for those who like to scroll through everything.
2. **Show one page of the manual at a time, always.** Best for screen readers and calmest, but it takes away scrolling on from page to page, which the project lead chose the layout for.
3. **A switch, off as standard.** Everyone gets what suits them; who needs it must find it.

For checking it:

1. **Only look at the script's text.** Cheap, but it can't tell whether anything works.
2. **A browser driven by a library** (Playwright and the like). Thorough, but a large new tool to install and keep.
3. **A small script put at the end of the guide,** opened in the Chrome that GitHub's machines already have, which writes down what worked. Nothing new to install.

## Decision

- **Option 3 for the page:** **One page at a time**, a switch above the contents, remembered, off as standard. Search still finds everything, and so does the browser's own search where it can (`hidden="until-found"`). Beside it, **Print page** prints only the page being read, or the chapter at its first page. The guide stays one file.
- **Option 3 for the check:** `tools/user-guide/tests/browser.rs` walks the real guide in Chrome at two window sizes. GitHub's Documentation job requires it (`REQUIRE_BROWSER=1`); on a computer without a known browser it is left out.
- **What the manual must keep to** is checked with it (`tests/manual.rs`): no heading level left out, every table named, every picture with words, no link that says only "here" or "above", nothing named by its colour alone, and no paragraph over 120 words.

## Consequences

- A change to the guide's script that loses the keyboard's place fails on the pull request.
- Writers get four more things to keep to; the check says which page and which words.
- Whether one page at a time should be the standard is best judged by somebody who uses a screen reader. Changing it later is one line.
- The `/` key still jumps to the search. Taking it away is the project lead's to decide.
