# Dayleaf design

Windows, iOS and the web share one design. The web app (`cloud/dayleaf-sync-worker/public/`) is the
reference: exact values are in `css/tokens.css` and `css/app.css`; the screenshots here show the result.

Quiet, modern, warm. It is a tool: the user's words are the most visible thing. Its character comes
from three things only: a misty green ground with one sheet of paper on it, a round typeface, and the leaf.

## The leaf

A rectangle whose top-left and bottom-right corners are large, and top-right and bottom-left small.
Used for everything with a corner: selection, buttons, day cells, checkboxes, cards, menus, fields.

| Use | Large / small (pt) |
| --- | --- |
| Sheet, dialogs | 26 / 10 |
| Cards | 24 / 8 |
| Side panel (tasks and thoughts) | 20 / 8 |
| Days, entry line | 18 / 6 |
| Rows, buttons, fields | 14 / 5 |
| Chips | 13 / 4 |
| Checkbox, small controls | 9 / 3 |

Never more than one large shape inside another of the same size. No outlines around cards, no gradients.
Shadows only under the sheet, the entry line and what floats.

## Colours

| Token | Light | Dark |
| --- | --- | --- |
| ground | `#E9EEE8` | `#171B18` |
| paper | `#FCFDFB` | `#1F2521` |
| raised | `#FFFFFF` | `#29302B` |
| ink | `#222823` | `#E8ECE7` |
| soft ink | `#667067` | `#9CA69E` |
| faint | `#A0A9A1` | `#667067` |
| line | ink 9% | ink 10% |
| wash (hover, fields) | ink 5% | ink 6% |
| late | `#B4512A` | `#F0966A` |
| danger | `#C2372E` | `#FF7F74` |
| highlight | `#F3E58A` | `#6D6320` |
| panel, empty day | 46% ground over paper | same |

The accent comes from one hue, `leaf` (`#4F8A63`) unless the user picks another:

- accent: hue 88% + black / hue 80% + white
- accent soft (chosen tab, written day, chip): hue 15% / 26% over paper
- accent ink (text on accent soft): hue 62% + `#0C140E` / hue 42% + white

Text on the accent is `paper`.

## Type

Dayleaf Han Rounded, regular and bold only. Screen title 26 (phone 24) bold, card title 16 bold, text 15
(phone 16), diary and notes 16.5 with 1.85 line height, small text 13. Weight and shade carry the order, not size alone.

## Places

Four, always in this order: **Today, Calendar, Tasks, Notes**. Wide screens: a side column on the ground
(search, the four places with today's open task count, recent notes, settings at the bottom), and the sheet
beside it. Phones: the same four as tabs; search and settings are in Today's header.

- **Today** (home). Date and weekday; the week as a row of seven leaves; the diary, written straight on the
  paper; tasks (due that day, and on today also the late ones) and thoughts in a panel beside it, or under it
  on a phone. Choosing another day in the week shows that day here. A written day is filled with accent soft,
  the shown one with accent; up to three small leaf dots mean open tasks.
- **Calendar**. A month of leaf cells: the diary's first words and up to three tasks. A click opens the day.
  On a phone the cells hold only the number and a dot; the chosen day is summed up below.
- **Tasks**. Filter by tag; groups Late, Today, Next, No date, and Done folded.
- **Notes**. Folders as chips, notes as cards. Day notes and the task inbox are left out: they have their own places.
- **The entry line** stays at the bottom of Today and Tasks. Its left chip switches between task and thought
  (Tab does too). It reads `明天`, `週三`, `1/5` and `#tag` from what is typed and shows the date it understood.
  It replaces the round plus button.

## Behaviour

- Checking a task draws the tick (about 220 ms) and the row stays where it is.
- Editing happens in place. Deleting says so in a short notice that can undo it.
- Movement follows a finger or lasts 120 to 240 ms; none with reduced motion.
- Empty places say one short thing (`沒有要做的事`), without pictures.
- No explaining subtitles, badges or decorative labels.
