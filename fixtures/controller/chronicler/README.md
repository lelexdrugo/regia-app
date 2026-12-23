# The chronicler's oracle

What the Python prototype's controller did with the chronicler's scheduled operation, tick by tick, on one synthetic case. The driver that recorded it is the one of `../cases/` (see `../README.md`), in the private dossier, at the commit that `RECORDED.json` here cites. `crates/regia-conformance/tests/controller_chronicler_shadow.rs` replays it on the Rust tick and compares.

The case lives here, outside `../cases/`, so the replay of the eight cases and their `RECORDED.json` stay as they are.

## The case

Five synthetic projects have an Objective: `alpha`, `beta`, `gamma` and `delta` are active, while `epsilon`'s Objective is done. Nothing is ready, so no step starts. The chronicler runs at 19:00 every day, and the controller ticks four times, every 15 minutes from 18:50:

1. At 18:50, before the hour, the operation is only counted.
2. At 19:05, Claude's 5-hour window is at 90 %, so the chronicler is held back and the day is not marked.
3. At 19:20, the moviola's `due` says:
   - a snapshot is due for `alpha`, so `collect` runs and a chronicler's session starts;
   - none is due for `beta`;
   - `due` fails for `gamma`;
   - a snapshot is due for `delta`, but `collect` fails.
4. At 19:35, the day is done.

The local time is UTC on both sides: the driver pins the prototype's, and the replay injects the Rust's.

## Layout

The four files of a case in `../cases/`, with these differences:

- `case.json` has three more keys:
  - `operations`: the prototype's scheduled operations, as its configuration file holds them;
  - `moviola`: by project and command (`due`, `raccogli`), what the prototype's moviola answered, as `{exit, json, errore}`;
  - `spec`: the chronicler's specification, which the prompt carries whole.

  Its `usage` is a list, with one reading of the probes per tick.
- `python.it.json` has, in `config`, the operations and the chronicler's model policy as the prototype read them.
- `RECORDED.json` is this case's own.

The moviola's answers are the prototype's sentences, in Italian. The facts of `raccogli` have their keys in alphabetical order and a title past ASCII, so the line of the prompt that carries them has the same bytes on both sides.

## Replaying the case

Build the state as for a case of `../cases/`. Then add the scheduled operations' hook, with the chronicler on its own `Dry` surface. Its launches come before the steps' of the same tick, because the hook runs before the precheck. The test lists the divergences it allows and checks that each one occurs:

- **the kind** of a `due`: the product's word (`periodic`), not the prototype's (`periodico`);
- **the reason** of a `due`: the sentence of the product's catalog, in its language. The replay answers in English. The prototype's sentences are the Italian catalog's, so the two differ only by the language;
- **no `sync`**: the product has no `moviola sync` yet, so the chronicler's voice has no `sync` key, and the moviola gets no such call;
- **the prompt**: English, with the product's commands. It is compared through the parts both languages share.

## Recording again

This runs locally only, because it needs the private dossier. From the dossier:

```
python docs/app/ombra/driver.py --verifica
python docs/app/ombra/driver.py --esporta-cronista <this checkout>
```

`--esporta-cronista` refuses to run when the dossier's `tools/`, `policies/` or `docs/app/ombra/` have local changes. It rewrites the five JSON files here and leaves `../cases/` and this file alone.
