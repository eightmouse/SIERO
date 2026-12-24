# Progression guidance: presentation requirements

**Not implemented.** This records what I want SIERO to show later. No screen, command or engine result described here exists yet. Work on it starts only when the team engine has a contract for the data and its recommendation logic is validated.

## What I want to show

1. **Upgrade requirements on recommended equipment.** When a recommended team relies on an uncap or transcendence stage, the item says so.
2. **Farming opportunities on raids.** A relevant raid says which recommended equipment it can provide.
3. **Additional copies and missing equipment.** A team says which items the player doesn't have registered, and where one more copy would help.

## Rules for the interface

- **Assumed is not confirmed.** A state SIERO assumed never looks like one the player entered. The Inventory already does this: a copy with nothing said is a dashed gold "Not specified", a confirmed state is a solid blue button.
- **Not registered is not "not owned".** Say "not in your Inventory", never that the player doesn't have it.
- **The engine decides, the interface presents.** The interface never works out a requirement, a priority, a farming source or a number of copies on its own.
- **Unknown stays visible.** An unknown requirement, drop source or drop rate is left out or called unknown. It is never shown as zero or "none needed".
- **Guidance belongs to its result.** It is tied to one encounter, one strategy and the Inventory it was built from. When any of them changes, it is out of date and says so.
- **Suggestions never edit the Inventory.** The player registers what they obtained.
- **Every suggestion has a reason,** short on the item and in full in Details.

## What has to exist first

| Guidance | Needed from the engine and data |
| --- | --- |
| Upgrade requirements | The state each item was evaluated at, whether it was confirmed or assumed, and the lowest state the recommendation still holds at |
| Farming opportunities | Reviewed drop sources for each item and raid, with provenance and coverage |
| Copies and missing equipment | Teams built from the player's Inventory, the copies each one uses, and the validated effect of adding a copy |

Generated teams use the player's Inventory, and say which values were confirmed or assumed and which copies they use. The lowest state a recommendation holds at, reviewed drop sources and the effect of adding a copy are still missing.
