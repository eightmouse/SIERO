# SIERO

![Status](https://img.shields.io/badge/status-in%20development-8ab4ff)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)
![Game](https://img.shields.io/badge/game-Granblue%20Fantasy-3fa9ff)
![Built with](https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-orange?logo=tauri&logoColor=white)
![Platform](https://img.shields.io/badge/platform-Windows-lightgrey)
[![Support me on Ko-fi](https://img.shields.io/badge/Support%20Me-Ko--fi-F16061?logo=ko-fi&logoColor=white)](https://ko-fi.com/eightmouse)

**The strongest team you can build, not the strongest team in the game.**

SIERO is a free desktop app for Granblue Fantasy that helps you figure out what to bring to a fight. It is the answer to the questions everyone ends up asking: *"I don't have that character, what works instead?"*, *"Is this weapon worth using here?"*, *"Why isn't my team clearing?"*

Tell it what you own and which fight you are preparing for. SIERO works out a team that fits your collection (class and skills, party, weapon grid and summons) and shows its reasoning, so you can understand it, change it and make it yours.

> **In development.** SIERO has no public release yet; the first one will be version 1.0. Until then, this page shows progress, with previews added as each feature lands.

![SIERO: pick a fight and watch your team come together](docs/media/siero-flow.webp)

<sub>Interface preview with a sample collection: your profile, picking a raid, the build, and the finished team with its stats, sources and reasoning. The build step is staged for now; the real engine will drive the same screen once it is connected.</sub>

## What it does

- **Starts from the fight.** New Guild War, a raid you have never cleared, an event boss: choose the fight and SIERO suggests a full team for it, from class and sub-skills to characters, weapons and summons.
- **Works with what you have.** Add your characters, weapons and summons once, from screenshots or by hand. Missing a key piece? SIERO finds the closest option you do own and tells you what changes.
- **Explains every choice.** The result starts as a clean overview of the team. Tap any piece to see why it is there: what that character brings, what that weapon adds, which cap a grid reaches. Swap something out and SIERO tells you what you gain or lose.
- **Thinks in game mechanics, not tier lists.** Teams come from damage formulas, skill effects, caps and the fight's own threats, not from copying popular builds. When something is not modelled yet, SIERO says so rather than guessing.
- **Shares teams.** Send a team to a friend as a code or link. Anything they are missing shows greyed out, with the closest replacement from their own collection.
- **Helps during the fight** *(later)*. Reminders for key moments ("at 50%, use this skill"), raid callouts ready to copy, and a small always-on-top companion window.

## Who it is for

- Players who want a team that works, and want to understand why it works.
- Returning players who want to know what to bring to an event.
- Veterans who want to test ideas with their own collection, or see which upgrade would help most.

## Safe to use

SIERO never connects to the game, reads game traffic or automates anything. It only knows what you tell it, and everything stays on your computer.

## How SIERO checks itself

The community's best teams are a useful second opinion, not the rules: they are built for players who own specific pieces, and SIERO builds for whatever you own. So the engine is regularly run against every team on the wiki's raid grid pages (50 raids so far) and every difference is sorted:

- **better by SIERO's own math:** a pick the engine should have made but didn't. This is the number that must stay at zero, and it does.
- **not readable yet:** the piece does something the engine can't calculate yet. SIERO says so instead of guessing.
- **weaker, fully read:** both pieces are fully understood and SIERO prefers its own, with the numbers to show why.

What the engine can read today:

| | Read |
|---|---|
| Weapon skills, weighted by how often they are used | 68% |
| Character skills and buffs, weighted by how often they are used | 49% |
| Class skills | 462 skills across 81 classes |
| Raid threats: debuffs, dispels and heavy attacks each boss uses on the party | 69 raids |

These numbers go up with every update.

## Progress

| Version | What it adds | Status |
|---|---|---|
| 0.1 | Foundation: the app window, game data, storage | Done |
| 0.2 | The interface: home, fight picker and team view, shown with a sample team | Done |
| 0.3 | The engine: grid, characters, class and summons chosen by the damage formula, checked against community teams | In progress |
| 0.4 | Your collection: guided tour, screenshot import, browsing | Next |
| 0.5 | Team suggestions for any fight in the app, with reasons | Planned |
| 0.6 | Custom teams and sharing by code or link | Planned |
| 0.7 | Fight companion | Planned |
| 1.0 | Polish and first public release | Planned |

## Support

SIERO is free and always will be. If it helps you, you can support development on [Ko-fi](https://ko-fi.com/eightmouse).

## For developers

How SIERO is built, and how to run it from source: [docs/](docs/).

## License and credits

- SIERO's code is released under the [MIT License](LICENSE).
- SIERO's game data (stats, skills, raids, community teams) is adapted from [gbf.wiki](https://gbf.wiki), whose text and data are licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/). SIERO reworks the wiki's pages and tables into its own data pack, which is shared under the same licence. Details in [docs/data-license.md](docs/data-license.md). Thank you to the wiki's editors.
- Granblue Fantasy, its characters, art and story are the property of Cygames, Inc. Images shown in SIERO come from the game by way of gbf.wiki and remain Cygames' property; they are not covered by the wiki's licence. SIERO is a fan-made project and is not affiliated with or endorsed by Cygames.
- SIERO is free and non-commercial. Support on Ko-fi is optional and never unlocks anything.
