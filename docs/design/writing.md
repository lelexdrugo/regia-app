# Writing for regia

How the app speaks: every string a person reads in a window, in English and in Italian. The strings live in the Fluent catalogs, [`crates/regia-i18n/locales`](../../crates/regia-i18n/locales), one folder per language. The visual system is [`DESIGN.md`](../../DESIGN.md); behaviour is [`patterns.md`](patterns.md).

regia is a public desktop app. Its text should read like the text of the desktop apps people already trust, not like notes from the people who built it.

## Who reads it

- **The owner** opens the app several times a day to decide, often in a few minutes, early or late. They know the product's words.
- **Colleagues** open it once or twice a week. They don't know how regia works inside, and they shouldn't need to.

Write for the colleague. The owner won't mind.

## Voice

Plain, calm, brief. regia talks like a good assistant editor: it says what is there, what needs you, and what you can do. It doesn't explain itself, apologise at length, joke, or sell.

- **Say what the person needs, not how the app works.** GitHub, tokens, signatures, API limits, file formats, issue numbers and threat models belong in release notes and docs, not on screen.
- **Never promise the future.** No "not in this version yet", "coming soon", "arrives in a later release". Something that isn't built doesn't appear (see [patterns.md](patterns.md#only-what-exists)).
- **One idea, once.** If the heading says it, the text below adds something new or goes away.
- **Same thing, same word.** Use the glossary below; don't vary words for style.

## Rules by kind of string

### Headings and labels
- Short nouns, sentence case: "Updates", "Open at login", "Language". Not "Update settings" or "Language Preferences".
- A setting is its name and its choices. Add a note only when it answers a question the name can't, and keep it to one line.

### Buttons and actions
- A verb, and its object when the outcome isn't obvious: "Check for updates", "Restart to update", "Copy", "Retry".
- Name the action on confirmations. Never "Yes / No", "OK" or "Submit" when a verb fits.
- A button that starts a wait says it while it waits: "Checking for updates…", "Installing…". Use the ellipsis character (…), not three dots.

### Status and results
- State the outcome in a short sentence with a full stop: "You're up to date.", "Saved."
- Routine success is brief or silent. Say more only when it changes what the person should do next.

### Errors
An error answers, in this order and only as far as it's useful:
1. what didn't happen: "Couldn't check for updates.";
2. what to do: "Try again later." or a button that does it.

Don't show raw error text, codes, URLs or stack traces as the message. Log them (the core writes them to its log) and keep the screen in the person's language. The one exception is the dialog shown when the app can't open, which gives the error as it is, on its own line ([patterns.md](patterns.md#native-dialogs), "Native dialogs"). Don't blame the person and don't guess a cause you can't know.

### Empty and loading states
- **Empty:** say what will be here and, when there's one, the next step: "No moments yet." Distinguish "nothing yet" from "nothing matches" and from "couldn't read".
- **Loading:** name the real operation: "Loading the brief…". Prefer a skeleton in place to a sentence when the wait is short.

### Notices
A title that says what happened and at most one line of text, then the actions: "regia 0.0.7 is ready" · "Restart to update" · "Later". See [patterns.md](patterns.md#notices).

## Both languages

- **Write complete messages.** Never build a sentence from fragments in code: word order changes between languages. Use Fluent variables (`{ $version }`) and selectors for plurals.
- **The product's name is a term,** `{ -product }`, never written out in a string.
- **Italian:** use the informal *tu*, as Italian desktop apps do ("Hai l'ultima versione.", "Riprova più tardi."). Use the impersonal form for errors: "Impossibile cercare aggiornamenti." Use real apostrophes and accents (è, perché), and avoid English loanwords when an everyday Italian word exists ("impostazioni", not "settings").
- **English:** contractions are fine ("Couldn't", "You're"). Sentence case everywhere.
- **Leave room.** Italian runs about 20–30 % longer than English. Don't size a control to the English text.
- **Same meaning, not the same words.** Translate what the string does for the person, not word by word.

## Glossary

The product's own words. Use these, and only these, for these things.

| English | Italiano | Meaning |
|---|---|---|
| brief | brief | the queue of what waits for you |
| project | progetto | what you work on, with its tasks, its folder and its story; never GitHub's Project, which is the tracker's board |
| tracker | tracker | the place on GitHub where the app keeps every task: the issues of a repository, and the board of their states |
| Inbox | Inbox | the list where new ideas arrive, in your own words |
| desk | scrivania | the app's place for ideas that aren't a project yet; on screen it is never called a project |
| decision | decisione | a question only you can answer, which the task waits for (a "gate" inside the team, never on screen) |
| proposal | proposta | new work an agent suggests: nothing starts until you approve it |
| moviola | moviola | a project's history, replayed |
| moment | momento | one point in the moviola |
| direction | direzione | a road the project took: the main line or another, one row of the moviola's timeline (never a "lane") |
| problem | problema | a moment when something went wrong: a job that failed, defects, a stall (an "exception" in the format, never on screen) |
| project status | andamento del progetto | how the project was doing at a moment: on track, at risk, or waiting for you (never "health") |
| board | bacheca | the tracker's board of states on GitHub, which GitHub calls a Project |
| possibly forgotten | possibili dimenticanze | what the app finds that no task follows (the command line says "off the tracker") |
| console | console | what runs on its own: the controller and its log |
| controller | controller | the part that starts agents' work on its own |
| run | giro | one look of the controller for work, every few minutes |
| in use | in uso | what one alone can have at a time: the controller of a computer, the orchestrator of a project |
| note | nota | what closing the dailies saves, and the next dailies start from |
| tour | visita | the guided demo's walk through the screens, one step (passo) after another |
| task | task | one unit of work in the tracker |
| update | aggiornamento | a new version of the app |

Words to keep off the screen unless the person has a reason to know them: *round*, *lock*, *gate*, *dossier*, *commit*, *push*, *precheck*, *chronicler*, *slice*, *not ported*, *token*, *manifest*, *signature*. If a screen needs one, explain it in the help, once.

A *step* is one of the setup's or of the tour's. What the controller starts on a project is an agent: "an agent started", never "step started".

When a word of the product first appears on a screen a newcomer sees, half a sentence says what it is: "the Inbox, the list where new ideas arrive".

## Before and after

| Instead of | Write |
|---|---|
| This is version 0.0.5. Updates come from the app's public releases on GitHub, with no account needed, and nothing installs until you say yes. | Version 0.0.5 |
| This screen is not in this version yet: it comes with one of the next. | *(no screen: the section doesn't appear)* |
| This version does not read the controller's warnings yet. | *(no block)* |
| Couldn't check: GitHub limits how often a computer without an account may ask: try again within the hour | Couldn't check for updates. Try again later. |
| This is the latest version. | You're up to date. |
| written | your answer is on the tracker |
| Health: healthy | Project status: on track |
| `D3` | `?/3`, and a line that says "3 defects, not known how many closed" |
| You consented to this permission mode on Dec 22. | On Dec 22 you agreed that the controller's agents work without asking your permission, with access to your files, your programs and the network. |
| open-day held orchestrator, expires in 25 min | Project open-day in use by the agent orchestrator. Free again when the work ends. |
| Closing writes the note in the dossier and commits it alone. | The button saves a note of these dailies. It changes no task and writes no other file. |
| It applies to the app at once, without reloading. The command line still follows the system's language. | *(no note)* |

## Checks

`cargo test -p regia-i18n` fails when a catalog promises a future version or talks about versions that don't have something yet (see `crates/regia-i18n/tests/copy.rs`). It can't judge tone: that's for review, with this file.
