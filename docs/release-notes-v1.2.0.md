# MCP Raptor Player 1.2.0

Changes since 1.1.0.

## New features

### Breaks on air only
- New **Window › Automatic breaks** preference: **on air only** (default) or **always**.
- With **on air only**, the playlist holds only music:
  - in EDITOR mode the schedule queues no breaks, and the airings that pass meanwhile don't count as lost;
  - in ON AIR mode each break goes in at its time, at the natural cut between songs.
- Each queued break sits between new **Break start** and **Break end** markers, which work like a fixed block.
- Leaving ON AIR removes the queued breaks that haven't played yet.
- Breaks can also be removed by hand, in EDITOR mode, with right-click › **Remove the queued breaks**. The item is always in the menu, disabled when there is nothing to remove, and asks for confirmation first. Order spots that didn't air are made up in the next break on air.
- Saved playlists never include queued breaks, and queued breaks don't count as an unsaved change. If the program closes while on air, the break already queued comes back when it opens again.
- New MCP tool `quitar_tandas_encoladas` removes the queued breaks, in EDITOR mode.

### Questions inside the window
- Every confirmation and notice now appears as a card inside the window that asks. Examples: clearing the playlist, removing tracks, removing from the catalog, exiting while music plays, removing a break or an order.
- The card dims the window and has a colored border: blue for information, orange for warnings, red for errors. Enter picks the main button and Escape cancels.
- The playlist, the clock, breaks, effects and MCP keep working while a question is open. A card can't hide behind another window.
- File and folder pickers are still the system's, but they no longer pause the program while open.

### Search
- Empty quotes find what has no value for a field. `genre:""` finds songs with no genre and `type:""` finds unclassified items; `-genre:""` finds the opposite.
- A space after the colon is accepted: `type: song` is the same as `type:song`.

### Effects
- New defaults for the effects panel: effect at +3 dB, separation 10 dB, ducks in 0.24 s and returns in 1.2 s. Double-clicking a control restores its default.

## Fixes
- **Stop while ON AIR froze the program.** After the fade, the question about leaving ON AIR blocked everything. It is now an in-window card, and the broadcast goes on while you decide.
- **Crash on exit** while audio was open is fixed. Crash logs now include a backtrace.
- **Duplicate spots in a break.** A spot was added twice when it was both a fixed spot of the break and assigned by an order. It now airs once and counts for the order. A second order for the same file still adds another airing.
- **Effects panel cut off** at the right edge on Full HD screens.
- **Spanish spelling.** The Spanish interface, MCP texts, logs and manual now use the correct accents: música, catálogo, título, próxima, sábado and so on. Searches accept prefixes with or without accents, so `año:1997` and `anio:1997` both work.
- **Days of the week** in schedules now follow the interface language (Mon, Wed, Sat) instead of always showing Spanish.
- **Spanish text in English.** The preview output tooltip and the "just now" weather age showed Spanish in the English interface.
- New monthly files of the commercials log use the accented column names. Earlier files keep their headers.

## Documentation
- The manuals (Spanish and English, HTML and PDF), their screenshots and the MCP connection guide were updated for all of the above.
