# Zombo

Zombo is an offline Bevy tower-defense game set at a woodland outpost. Prepare the fort during the day, then hold the wall against increasingly large waves of infected. The first nights end with a single boss. From night four, boss groups attack from multiple sides. Survive and clear the remaining horde to reach dawn.

## Play on Windows

From the repository root, run `cargo run`. Once the dependencies are cached, `cargo run --offline` builds and launches without network access. Select **Single Player** for the standard campaign or **Local Practice** for shorter nights and extra starting scrap. Enter a player name, load the battlefield, and select **Begin night** when ready.

| Control | Action |
| --- | --- |
| Mouse drag, WASD, or arrow keys | Pan the map |
| Mouse wheel | Zoom around the cursor |
| Home | Return to the outpost |
| Hover over an enemy | View its portrait, live health, combat stats, and counters |
| Click a mount or building | Open its controls. The Armory also lists all weapon mounts. |
| Enter or **Begin Night** | Start the next night |
| F during combat | Take control of a soldier or return to commanding the outpost |
| WASD, mouse aim, and left click while controlling a soldier | Move within the fort, aim, and fire. Hold left click to keep firing. |
| Space or the night timer's pause button | Toggle combat pause while keeping the map available for inspection |
| Esc | Cancel placement, close a panel, or open and close the in-game menu |
| Ctrl+Shift+↑ | Add 10,000 ammo, 10,000 fuel, 10,000 scrap, and 100 people, and raise the next night by one level |

During combat, the cheat adds resources immediately and applies the extra night level at dawn.

Open **Save Game** from the in-game menu to create a named local save, then use **Load Game** from the main menu to resume it. Windows stores saves in `%LOCALAPPDATA%\Zombo\Saves`.

## Defending the outpost

- **Weapons.** Wall mounts hold machine guns, cannons, rotary turrets, flamethrowers, and flak. Three camp emplacements hold mortars, artillery, and missile launchers, which can lob shots over any side of the wall. Set a weapon to **Horde density** for crowded lanes or **Most armored** to direct piercing fire at plated targets. Build and improve weapons during the day.
- **Enemy weaknesses.** Fire hits Tinderwalkers hard. Cannons pierce Riot Husk armor. Explosives punish Blisterbacks and Ironbacks. Flak is especially effective against Shardlings.
- **Fortifications.** Repair and reinforce the wall or convert it from wood to stone, then metal. Upgrade the outer fence from simple to tall to reinforced, electrify it, or dig a water moat to slow attackers. Use Engineering to place a watchtower and one searchlight per wall in marked wall slots. Searchlights spend fuel to reveal and slow zombies in their beams and increase weapon damage against them. Upgrade each light’s range and clarity at Engineering.
- **Traps.** Pick a land mine, wooden stakes, a pit, a fire trap, or a shock trap from the Engineering depot. Click dry, clear ground outside the walls to place one at a time, then press Esc to finish.
- **Shelter.** Assign survivors to Research for research points, Engineering for scrap, the Armory for ammo, Expeditions for fuel, or Soldiers for defense. The shelter previews the next dawn's production. New arrivals and returning crews join the unassigned pool.
- **Soldiers.** Guards muster in camp, move to wall posts after dark, and rally to active breaches. Each rifle uses ammo from the outpost's stockpile. Press F at night to take control of a guard when you have at least one assigned.
- **Expeditions.** Road scouts, salvage convoys, and deep recon take one, two, and three nights respectively. Each uses crew, ammo, and fuel. Expeditions can find resources, technology, and recruits, return with casualties, or go missing. Spend recovered technology and scrap to repair up to three jeeps. A jeep costs extra fuel on a trip and improves survival and rewards.
- **Research.** Spend research points and scrap at the Research workshop. The tree covers weapon and sight range, fuel, scrap, and recruitment. Salvage Sorting unlocks Community Outreach, which brings two more survivors each dawn. Its Radio Network upgrade adds another three.

Wall sections take damage independently. Nearby infected converge on an open breach, and the run ends when one makes it into the fort. The Multiplayer button is reserved for a future mode.

## Art and audio

The menu, loading flow, and controls are adapted from Stellarion. Zombo's scenes, fort structures, and infected were created for this prototype. The weapon sprites, muzzle flashes, explosions, and corresponding sound files were copied from Fortress for the local prototype. Fortress credits 3HST for the weapon sprites and points to [Bill Doors’ Turret Collection Retexture](https://steamcommunity.com/sharedfiles/filedetails/?id=2915717417). Confirm the applicable art and audio permissions before redistributing these files.

## Checks

Run `cargo fmt --all -- --check` and `cargo test --offline` after dependencies are cached.
