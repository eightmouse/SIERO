# SIERO

![Status](https://img.shields.io/badge/status-in%20development-8ab4ff)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)
![Game](https://img.shields.io/badge/game-Granblue%20Fantasy-3fa9ff)
![Built with](https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-orange?logo=tauri&logoColor=white)
![Platform](https://img.shields.io/badge/platform-Windows-lightgrey)
[![Support me on Ko-fi](https://img.shields.io/badge/Support%20Me-Ko--fi-F16061?logo=ko-fi&logoColor=white)](https://ko-fi.com/eightmouse)

**The strongest team you can build, not the strongest team in the game.**

SIERO is a free desktop app for Granblue Fantasy that helps you figure out what to bring to a fight. It is the answer to the questions everyone ends up asking: *"I don't have that character, what works instead?"*, *"Is this weapon worth using here?"*, *"Why isn't my team clearing?"*

The goal is simple: choose a fight and SIERO works out a team that fits your collection, from class and sub-skills to characters, weapons and summons. You can inspect the setup and its reasoning to understand what the team brings to the encounter.

> **In development.** The real team builder is now running in the desktop app for seven supported encounters, and it picks from the characters, weapons and summons you register. Automatic collection recognition and wider encounter support are still in development. There is no public release yet. The first is planned for version 1.0.

![SIERO desktop preview: choose Atum, build a Water team, explore its equipment, reasoning and details](docs/media/siero-flow.webp)

<sub>Recorded in the running Windows app using the development test inventory. The elemental reveal, generated composition and evaluation shown here come from a real build.</sub>

## What it does

- **Starts from the fight.** Browse raids by tier or element, or use the Builder filter to find supported encounters. The current pilot covers Atum and the six Omega III raids. Choose Auto, Charge Attack or Normal Attack where available.
- **Builds a complete team.** SIERO evaluates a class, sub-skills, front line, reserves, weapon grid and summons together. Once the build is ready, an elemental reveal introduces the party. Reduced motion is supported.
- **Shows the reasoning.** The team appraisal highlights available skills, raid checks and team fit. Select a character or equipment group to explore the supporting effects and sources. Important limitations are visible throughout.
- **Shows the numbers.** Inspect the grid and summons slot by slot. Open Details for calculated equipment ATK, modifiers, auras and their conditions. Uncalculated values are marked explicitly.
- **Keeps Proven Teams close.** Explore community-recorded setups for comparison and return to your generated team. Their reference evidence and the builder's evaluation remain distinct.

## Who it is for

- Players who want a team that works, and want to understand why it works.
- Returning players who want to know what to bring to an event.
- Veterans who want to test ideas with their own collection, or see which upgrade would help most.

## Safe to use

SIERO never connects to the game, reads game traffic or automates anything. It only knows what you tell it, and everything stays on your computer.

## How SIERO checks itself

Community-recorded teams are a useful second opinion. SIERO's builder evaluates the pieces available to it using game mechanics and the encounter's requirements. I use those reference teams and controlled test setups to check the engine's calculations, choices and limitations as development progresses.

The current pilot can evaluate supported weapon skills, summon auras, class and character tools, and a subset of encounter requirements. Its tests cover all six elements and check that the displayed composition and evidence match the engine's result.

A recommendation is a starting point for planning a fight. Timing, clear probability, damage forecasts and Full Auto outcomes still need more work. SIERO shows where an encounter check is unverified or an effect is outside its current evaluation.

## Progress

| Version | What it adds | Status |
|---|---|---|
| 0.1 | Foundation: the app window, game data, storage | Done |
| 0.2 | Desktop interface: Home, raid picker, party, equipment, appraisal, themes and elemental reveals | Done |
| 0.3 | Recommendation engine and encounter-specific evaluation for seven encounters | Done as a pilot |
| 0.4 | Engine, refined interface, wider game data and artwork working together in one app ([details](docs/milestone-0.4.0.md)) | Private development checkpoint |
| 0.5 | Your collection: screenshot recognition, manual entry and inventory management | In progress: manual entry and inventory management work, teams don't use them yet |
| 0.6 | Team suggestions for wider encounter coverage, deeper mechanics and evaluated alternatives | Planned |
| 0.7 | Custom teams and sharing by code or link | Planned |
| 0.8 | Fight companion | Planned |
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
