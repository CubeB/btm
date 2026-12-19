# Decisions that may not conform

- A page's own button for another page that is `SPEEDS`, `VISUALS`, `SOUND` or `MUSIC` releases the menu's button of the page that closed; `CANCEL` and `PREV` do not. `VISUALS`, `SPEEDS` and `CANCEL` as the closing page are Unrecorded in 4.11, so I extended the recorded `SOUND` and `MUSIC` behaviour to `VISUALS`/`SPEEDS` (same radio group) and not to `CANCEL` (like `PREV`).
- Dialogs and menus other than the unit information dialog, the score panel and the chat line, at a size other than 640 by 480, are centred with the match's W and H by the 4.3.3 formulas; no recording confirms their pixels.
- The chat line, the tab menu and the share dialog at another size are placed at `ypos` plus the match's height (4.3.3); their pixels there are Unrecorded.
- `+switchalt` outlives nothing: the option is reset at `Load` only, and a second `+switchalt` leaves it on (Unrecorded, my choice).
- Alt+digit with the swapped-digits option opens the build menu page as the plain digit did (needs a focus unit); no recording of it.
- The size of the clear when leaving a match at another size is the host's grown `screen`, tracked as the larger of each axis; the exit menu's blank at another size is Unrecorded.
- Sizes are clamped to 640..3840 by 480..2160; a size outside is Unrecorded.
- The lag hourglass keeps its 640 place and the overlay is bounded by the screen's height at another size (Unrecorded).
