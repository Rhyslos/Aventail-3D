# 0373. The front page is short, and progress has a page of its own

- **Status:** Accepted
- **Date:** 2026-12-30

## Problem

The README was over 18,000 words: the progress tracker, the history and old pictures came before how to install the app, and nothing was said to people with a disability. The accessibility review found two more things in it (F-710 and F-737):

- **Bars drawn with 13 signs** showed how far each phase was. A screen reader reads such signs one by one, and the heading above already said "7 of 7".
- **Eleven folds were all called "Milestones"**, so somebody going from one to the next couldn't tell them apart.

Asked what people should see first, the project lead chose to rework the whole front page, as he had done for another project of his: it was "so much better than having a 'huge screaming page' of things that people otherwise don't care about".

## Options

1. **Move "Installing" to the top** and leave the rest. Little work, but still a page of 18,000 words.
2. **Fold everything but the first part.** Short to look at, but still long to load, to search and to hear.
3. **A short page, and the rest in a file of its own.** What visitors need is in one place, and who follows the work has the other.

## Decision

Option 3.

- **`README.md` is the front page:** what the app is, how to get it, the manual, where it's up to, what to do if you have a disability, helping out, who made it. Then the pictures, in the order the work goes: modelling, UVs, painting, materials, sculpting. Each opens large when clicked and has words for who can't see it. The project lead saw it as a picture and approved it.
- **Every word on it is the project lead's to decide.** A session proposes a change and never just makes it.
- **`docs/PROGRESS.md` holds the rest:** the status, the progress tracker, "Further ahead", the history, the snapshots and "Why". The pull request that finishes a milestone updates it there.
- **Other parts went where they belong:** building from source, the list of documents and what the licence allows to `CONTRIBUTING.md`; installing was already in the manual.
- **In the tracker, the headings alone say how far a phase is** ("7 of 7"), and each fold has its own name ("Milestones of Phase 1").
- **The logo has a second drawing for a dark page,** `assets/logo-dark.svg`: the same with a thin light ring, as its dark disc nearly vanishes there.

## Consequences

- A test (`tools/user-guide/tests/front_page.rs`) keeps the front page under 400 words, counted as they are read on the page, without the words that stand in for pictures. It also checks that the links and pictures of both files exist.
- Older records and log lines that speak of "the README's tracker" mean `docs/PROGRESS.md` now; they stay as written.
- The five pictures show the app as it was on 30 December 2026, and need taking again when it looks different.
- If the logo is redrawn, both drawings change.
