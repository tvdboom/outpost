# Zombo

Zombo is an offline Bevy tower-defense game set at a woodland outpost. Prepare the fort during the day, then hold the wall against increasingly large waves of infected. A boss arrives near the end of each night. Survive and clear the remaining horde to reach dawn.

## Play on Windows

From the repository root, run `cargo run`. Once the dependencies are cached, `cargo run --offline` builds and launches without network access. Select **Single Player** for the standard campaign or **Local Practice** for shorter nights and extra starting scrap. Enter a player name, load the battlefield, and select **Begin night** when ready.

| Control | Action |
| --- | --- |
| Mouse drag, WASD, or arrow keys | Pan the map |
| Mouse wheel | Zoom around the cursor |
| Home or **Focus fort** | Return to the outpost |
| Click a mount on the map or command panel | Select a weapon or an empty slot |
| Esc | Cancel trap placement or pause |

## Defending the outpost

- **Weapons.** Eight weapons use ammo or fuel and fire automatically. Set target priority, fire rate, and special loads or fuel flow by mount. Build and improve weapons during the day. Mortar shells arc above the ground and deal area damage on impact.
- **Fortifications.** Repair and reinforce the wall or convert it from wood to stone, then metal. Build an outer fence to intercept attackers and electrify it to shock those at the perimeter using fuel. A watchtower extends weapon range. A tracking searchlight spends fuel and boosts damage against illuminated targets.
- **Traps.** Pick a mine, pit, or fire trap from the day panel, then click clear ground outside the walls. Mines detonate once, pits injure and slow several targets before filling, and fire traps ignite nearby infected.
- **Shelter.** New people arrive each dawn. The shelter produces ammo, fuel, and scrap based on its population and work focus. People away on expeditions do not contribute until they return.
- **Expeditions.** Road scouts, salvage convoys, and deep recon take one, two, and three nights respectively. Each uses crew, ammo, and fuel. Expeditions can find resources, technology, and recruits, return with casualties, or go missing. Spend recovered technology and scrap to repair up to three jeeps. A jeep costs extra fuel on a trip and improves survival and rewards.

The main wall reaching zero ends the run. The Multiplayer button is reserved for a future mode.

## Art and audio

The menu, loading flow, and controls are adapted from Stellarion. Zombo's scenes, fort structures, and infected were created for this prototype. The weapon sprites, muzzle flashes, explosions, and corresponding sound files were copied from Fortress for the local prototype. Fortress credits 3HST for the weapon sprites and points to [Bill Doors’ Turret Collection Retexture](https://steamcommunity.com/sharedfiles/filedetails/?id=2915717417). Confirm the applicable art and audio permissions before redistributing these files.

## Checks

Run `cargo fmt --all -- --check` and `cargo test --offline --bin zombo` after dependencies are cached.
