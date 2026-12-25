# Account answers in Inventory backups

Status: **draft, reviewed by Collection Systems Engineering, not approved, nothing built.** It needs a new version of the player file (`user.sqlite` version 4), so it needs my approval before any code.

## The problem

What the player says about their account is one JSON object, `siero.account`, in the app window's local storage: classes and class skills they have or don't have, the sub aura slots, and the skills of single weapons. The Inventory is in `user.sqlite`. Every backup is a copy of `user.sqlite`, so none of them holds the answers.

- Losing the app window's data loses the answers, and no backup brings them back.
- Putting an Inventory backup back leaves newer answers beside older copies. Weapon skills belong to one copy by `uid`, and a new copy can later get a `uid` again.

## Proposal

Keep the answers in `user.sqlite`. The backups SIERO already makes then hold them together with the copies, without a second file or a second kind of backup. Local storage keeps a second copy, which is never the first source.

### Storage (version 4)

| Table | Key | Holds |
| --- | --- | --- |
| `account_unlocks` | `kind`, `id` | `unlocked`: 1 have it, 0 don't have it. No row means not said |
| `account_weapon_skills` | `uid`, `slot` | `skill`. `uid` refers to the copy in `owned_weapons` |
| `account_state` | one row | `sub_aura_slots` (1, 0 or empty for not said) and `origin`: `empty` until the old answers have been taken over, then `set` |

- Tables are `STRICT`, with checks on `kind`, `unlocked`, `sub_aura_slots` and `origin`.
- Not said, have it and don't have it stay three different things. An `id` the catalog no longer has is kept.
- The item of a weapon isn't stored a second time. A copy never changes its item, so the request reads it from `owned_weapons`.
- A removed copy keeps its row, so undoing a removal brings its skills back. The record a command returns, and local storage, include them too, marked as removed and with their `item_id`. Only the request leaves them out.
- Because of the reference, a later version that rebuilds `owned_weapons` fails while foreign keys are on. Upgrades therefore switch them off before the transaction, run `foreign_key_check` before the commit, and switch them on afterwards. The check of a new backup runs `foreign_key_check` too, because `integrity_check` doesn't find a broken reference.

### Writing

- A command changes only the answers it names. It takes a list, because **I have all** sets many at once. One list is one transaction.
- Every command returns the whole record, read in the same transaction. The window shows that and writes that to local storage, never its own memory. Two open windows then can't undo each other's answers.
- The first change of a session makes the routine backup first, like an Inventory edit. If the backup or the write fails, nothing is saved, the screen goes back to the saved answers and says so.
- Answers don't raise the Inventory revision, so they need their own path beside `Store::write`, with the same backup and error handling. The request carries the answers, so a team still notices a change.
- While `origin` is `empty`, every answer command is refused.

### Taking over today's answers

1. The upgrade makes a checked `user-before-v4-…` backup, adds the empty tables and changes no copy.
2. At the start the window hands over its old record. Adding items waits until that attempt has ended, whatever its result. Only answers wait for it to succeed. Whether `origin` is `empty` is checked inside the write transaction. A second window gets the stored answers back instead.
3. `origin` becomes `set`, also when there was no old record.
4. The take-over makes no routine backup and doesn't count as the session's first change.
5. If it fails, the old answers are shown but can't be changed, and the player can try again. The Inventory works as usual.

Special cases in the old record:

| Case | What happens |
| --- | --- |
| Same class or skill as have it and don't have it | Not said |
| Weapon skills whose copy isn't in the file, or is another item | Left out, also from local storage. The player is told which weapons |
| Damaged | The raw text is first kept under `siero.account.damaged`. Then SIERO starts without answers and says so |
| Written by a newer SIERO | Not taken over and not overwritten. `origin` stays `empty`, answers can't be changed, and SIERO says why |

### Putting a backup back

| Backup | Result |
| --- | --- |
| Holds answers (`set`) | Its answers are used, and local storage follows. If local storage said something else, that record is first kept under `siero.account.replaced`. The answers are compared, not the text, and a missing record is no difference |
| From before this change, or `empty` | The answers on this computer stay. They are taken over again at the next start |

The two kept records hold the latest one each and apart, so one never overwrites the other. Local storage of a newer SIERO is never overwritten, in either case.

In the second case a weapon's skills could only reach the wrong copy if an older backup was put back before, or if the file came from another computer. The same can happen if the take-over fails after a backup is put back, and a new copy of the same weapon gets the old `uid` before it succeeds. These cases are rare, and the design accepts them.

### Other storage states

- **Damaged or newer player file:** the answers are shown from local storage and can't be changed, like the Inventory.
- **Test session (`temporary`):** answers live in memory. Local storage is neither read nor written, and nothing is taken over.

## What the player sees

- Under Account: "Saved with your Inventory." It doesn't promise that the latest answer is already in a backup, because a backup is made before a session's first change.
- No new step and no question at the first start. A message appears only if something was left out, damaged or couldn't be saved.

## Consequences

- SIERO builds that check the file version can't open the upgraded file. They say that a newer SIERO upgraded it, and leave it alone. Going back means putting the `user-before-v4-…` backup in place, without anything changed since.
- A session with only answers uses one of the routine backups. It holds the whole Inventory, so nothing current is lost, but the backups reach back less far.
- Backups are on the same disk as the Inventory. This change doesn't protect against losing the disk.

## My decisions

1. Build this, including version 4 of the player file.
2. Keep five routine backups instead of three. Recommended, because answers now use them too.

## Not included

- Name, player ID, crew, favorites and looks. They don't affect teams.
- **Save a backup** and **Restore a backup** buttons. Today a backup is put back by hand with SIERO closed. Buttons are a separate step that works better after this one, because one file then holds everything.

## Considered and not recommended

- **A second file beside each backup:** no new file version, but the two can be separated or come from different moments, and local storage still has to be written back by hand.
- **The JSON object as one value in `user.sqlite`:** less work, but two windows would overwrite each other's answers.

## Checks before it is accepted

- **Upgrade:** from versions 1, 2 and 3, empty and populated, stopped at every step. Every copy and `uid` as before.
- **Take-over:** once, with two windows, stopped halfway, and with every special case above. An answer attempted before it and after a failed one. Adding an item works after a failed one and with a newer record. A damaged record is kept.
- **Answers:** two windows in turn, then an old backup put back. **I have all** stopped halfway. Removing and undoing keeps the skills. A full disk and a failed backup change nothing.
- **Backups:** both kinds put back, one of them older than local storage. The three answers stay apart, and weapon skills are on the right copy.
- **Test session:** local storage is untouched.
- **Teams:** the same request before and after taking over, apart from skills of removed copies, which are no longer sent.
- All of it with test data and the review build, never with the real Inventory.

## Who does what

Collection Systems Engineering: the file version, storage, backup, commands, take-over and their tests. UI/UX: handing over the record, local storage, the Account screen, messages and the desktop check. The engine's request and result don't change.
