<div align="center">

# Outpost
### An asymmetric siege game for browser and desktop

<br><br>
[![Play](https://gist.githubusercontent.com/cxmeel/0dbc95191f239b631c3874f4ccf114e2/raw/play.svg)](https://tvdboom.itch.io/outpost)
<br><br>
</div>

<img src="scenery/woodland-outpost.png" alt="The woodland outpost and its fortified perimeter by day">
<img src="scenery/research-workshop.png" alt="The Outpost research workshop with the Weapons tree open">
<img src="scenery/night-siege.png" alt="The illuminated fort and its northern wall during a night siege">

<br>

## 📜 Overview

Outpost is an asymmetric siege game set at a woodland fort. Play as the survivors or command the
Hive that surrounds them. Each side prepares during the day and fights over the same outpost at
night.

### Win conditions

- **Outpost** Keep at least one fort patroller alive for as many nights as possible.
- **Hive** Break through the defenses and kill the last fort patroller to win.

### Day and night

By day, the Outpost assigns its workforce and builds defenses while the Hive forages and prepares
brood. At dusk, the brood emerge and attack the perimeter. The survivors repair, resupply, and
prepare again at dawn.

<br>

## 🎮 Gameplay

### Single player and LAN

In solo play, select **Single Player**, choose **Outpost** or **Hive**, then select **Begin Night**
when your preparations are complete. The computer plays the opposing faction. You can save, pause,
and change combat speed in solo games. The browser version supports solo play on computers,
phones, and tablets.

In solo Outpost, each assigned Armorer produces 43 ammo and each assigned Engineer
produces 22 scrap at dawn before research bonuses. The Hive brings in larger groups
and heavier brood as you survive.

1. For LAN play, both players open the desktop version and select **Multiplayer**.
2. One player selects **Host Game**. The other enters the address shown in the host's lobby and
   selects **Join Game**. The default port is TCP 27471.
3. Each player selects a faction. The host selects **Start Game** once both slots are filled.
4. Select **Ready for Night** when your preparations are complete. Changing your preparations
   clears your readiness. Night starts as soon as both players are ready.

In LAN games the host runs combat at 1× and streams the live battlefield to the other player.

### Defending the Outpost

#### Prepare during the day

- **Shelter.** Assign Researchers, Engineers, Armorers, and Scouts to produce research points,
  scrap, ammo, and fuel at dawn. Everyone else serves as a soldier. The outpost reserves two
  soldiers per guard tower and at least one to patrol the fort.
- **Research workshop.** Spend research points and scrap on the **Weapons** and **Utility** trees.
  Scroll sideways to see later projects. Research **Cannon** to open **Explosive ordnance**, which
  leads to **Bazookas** and **Blast engineering**. **Blast engineering** unlocks **Mortar**, which
  leads to **Missile launcher**. In Utility, **Workshop methods** improves research output and
  opens upgrades for ammo, fuel, and scrap production. **Jeep** leads to **Route mapping** and
  then **Field recovery**, which improves expedition technology rewards. Utility also includes
  searchlights and survivor recruitment.
- **Engineering depot.** Open **Perimeter** to repair damaged wall sections, reinforce the wall, or
  upgrade it from wood to metal and then stone. Build or upgrade the outer fence, electrify it, or
  dig a water moat to slow attackers. In **Traps**, choose a trap and place it on visible, dry
  ground clear of other defenses. Inspect placed traps during the day to see their effects or
  sell them for half their scrap cost.
- **Traps.** Use stakes to hold brood where your weapons can reach them. Pits injure and slow
  enemies for eight uses, shock traps damage and slow groups for three uses, and fire traps leave
  a burn area for six seconds. **Salvage sorting** opens two Utility projects. **Trap capacity**
  raises the limit from 24 to 36. **Metal barriers** replaces existing wooden stakes for free and
  lets you place new metal barriers for 38 scrap each.
- **Guard towers and searchlights.** Inspect the circular wall markers to build them. Guard towers
  inherit the wall material, extend night vision, and increase mounted weapon range when active.
  Each tower needs a crew of two soldiers, who fire farther from its platform. You can sell a
  tower during the day for half its build cost. Research **Searchlight design** to unlock
  searchlights. Each wall has two marked positions for towers or lights. With two lights on a
  wall, you can fit a guard tower alongside one of them.
- **Weapon mounts.** You start with one machine gun per wall. Inspect a mount during the day to
  install or remove weapons. Machine guns, cannons, flamethrowers, and anti-air guns fit wall
  mounts. Artillery and turrets also fit camp emplacements, which are required for mortars and
  missile launchers. Research other weapons' blueprints before installing them. **Field
  emplacements**, unlocked after **Flamethrower**, adds two exterior mounts per side for machine
  guns, anti-air guns, or flamethrowers.
- **Armory.** Compare all eight weapons and upgrade them through level 5. Each level gives machine
  guns 4 damage and 45 range. Artillery gains 5% of its base damage, 140 range, and 10 percentage
  points of armor penetration. Anti-air guns gain damage and fire rate, and flamethrowers gain
  damage and flame radius. Cannons, mortars, and turrets gain 34% of base damage and 24 range.
  Turrets also gain 5% of their base firing rate per level. Mortars can fire up to 3, 4, 4, 5, or
  5 shells per salvo at levels 1 through 5. Missile launchers gain range and fire rate while
  keeping the same damage per rocket. Their salvo limits by level are 3, 4, 6, 8, and 10 rockets.
- **Expedition garage.** Send a road scout for 1–2 days, a salvage convoy for 2–3 days, or deep
  recon for 3–4 days. Each trip uses available patrol soldiers, ammo, and fuel. Crews can return
  with resources, technology, recruits, or casualties, and they can go missing. Only one crew can
  be away at a time. Research **Jeep** to cut a day off every trip, to a minimum of one day.
  Returning crews arrive at dawn once the wave is clear.

#### Manage the siege

- **Match weapons to the brood.** Machine guns handle light ground brood. Use cannons and
  flamethrowers where enemies bunch up, artillery against armored brood, and anti-air guns
  against flyers. Anti-air defaults to **Airborne** for 1.8× base damage against flyers.
  **Ground** targets ground brood only and **All** engages both. Shots against ground brood deal
  55% of base damage at 65% range. At level 5, the three modes fire 7, 5, and 4 shots per second,
  respectively. Mounted machine guns and cannons target ground brood. The other weapon types
  can engage both ground and air, subject to the selected anti-air mode.
- **Manage ammo and fuel.** Inspect a mount to adjust its settings. Use the battle panel to
  change settings for every installed weapon of a type or buy emergency ammo or fuel with scrap.
  Every weapon can **Hold fire**. Ammo and fuel are charged when a shot fires. Upgrading to levels
  2 through 5 adds 2, 2, 3, and 4 respectively to the previous level's base cost per shot. The Armory
  shows the cost or range of costs at each level. At level 1, machine guns cost 1 to 5 ammo per shot
  and artillery costs 3 to 5 as you raise the fire rate. Cannons trade accuracy for range. Anti-air
  starts at 5 ammo per shot in every mode. A level 1 flamethrower costs 3 fuel per shot at 1× range,
  12 at 2×, and 24 at 3×.
- **Set targets and salvos.** Turrets can target **Closest**, **Strongest** by maximum health,
  or **Density** to favor groups. Mortars and missile launchers fire their salvos simultaneously
  from separate tubes, up to the selected salvo size and available ammo. Mortars target enemies
  within 30° on either side of the main target's direction. Missile launchers can engage targets
  in any direction. Both can cover a tight group of smaller enemies with one blast. They can
  focus up to three projectiles on a Large enemy or up to five on a Huge enemy in one salvo,
  based on how many hits the target is expected to need. Mortars start at 3 ammo per shell and
  missile launchers at 4 ammo per missile. Each step above a one-shot salvo adds one ammo to the
  cost of each projectile fired.
- **Control traps and visibility.** Set the minimum enemy size for mines, fire traps, and shock
  traps when placing them or in the battle panel. **Small** is the default. Choose **Medium** or
  **Large** to save charges for bigger brood, or **Never** to keep every trap of that type
  inactive. Inspect visible enemies to check their size, live health, stats, and counters.
  Searchlights use fuel to reveal brood beyond normal night vision and slow them by 8%. Weapons
  can fire on revealed brood within range.
- **Watch for breaches.** Wall sections take damage independently. Fort patrollers move to threatened
  sections as brood approach and cover gaps once they open. Tower crews stay at their posts.
  If the last patroller falls, the Hive wins even if tower crews survive. Injured soldiers show health
  bars, and casualties reduce the population. **Bazookas** equips one launcher for every four
  soldiers, rounded up. Each rocket spends three ammo and damages nearby brood. **Marines**
  follows **Bazookas** and gives all soldiers 150 health and 50% more damage with either weapon.

At dawn, use the **Night Report** to see how much damage each weapon type dealt and which brood
you faced. Use it to decide what to repair, resupply, or upgrade before the next night.

### Commanding the Hive

#### Grow the colony

- **Foraging chamber.** Assign workers to gather Biomass, Resin, or Essence, or staff the
  Evolution chamber to generate Evolution points at dawn. Spend Resin to grow nests,
  which provide more workers and raise the daily hatching capacity.
- **Evolution chamber.** Spend Evolution points and Resin on the Swarm and Colony trees.
  Research unlocks brood families, combat upgrades, and colony improvements. Unlock the
  **Fermentation chamber** to convert Resin into Biomass once per day.
- **Hatchery.** Set how many of each creature to hatch each day and choose its approach.
  Assignments carry over from day to day. A group uses one slot and may emerge in smaller
  clusters. Check the forecast to see which hatches you can afford when Biomass runs short.
  The Hive spends that Biomass at dusk. Spend Essence to raise each brood type up to level 5
  and increase its health and damage.
- **Assault tunnels.** Review where tonight's brood will emerge before committing to the night.

#### Attack the outpost

- **Pick brood for the defenses.** Undermaws tunnel under moats and outer fences. Gravecoils
  tunnel under moats and attack outer fences. Large brood step over outer fences, stakes, and
  metal barriers. The fort wall still stops ground attackers. Ditchvaults leap over moats and
  stakes. Bile drinkers spit venom, and mortarbacks lob acid from farther away. Hatchmothers
  carry six grit gnawers that spill out when they die. Iron bastions protect nearby brood, war
  chanters and bosses speed them up, and crown tarantulas boost nearby brood's speed, protection,
  and damage. Cinder
  lances, pike darters, and ash shrouds fly over the perimeter to attack soldiers.
- **Use your two night orders.** Brood hatch automatically. Spend an order to redirect the
  next hatch to another approach, use **Surge** to bring it out early, or use **Rally** to
  speed up the swarm for five seconds. Redirect toward an opening or rally when several
  hatches are already on the field.

<br>

## ⌨️ Key Bindings

### Keyboard and mouse

| Input | Action |
| --- | --- |
| `W`, `A`, `S`, `D` or arrow keys | Pan the battlefield. |
| Mouse drag | Pan the battlefield. |
| Mouse wheel | Zoom around the cursor. |
| `Home` | Recenter the camera on the outpost. |
| Left click | Open a building or chamber panel, or place the selected trap. |
| Hover | Inspect an enemy, weapon mount, or fortification. |
| `Esc` | Exit placement, close a panel, or toggle the in-game menu. |
| `Enter` | Start a solo night or toggle LAN readiness. |
| `E` | Open the enemy overview, which pauses solo combat. Close it with `E`, `S`, or `Esc`. |
| `R` | Open or close the Night Report during the Outpost day. |
| `Space` | Pause or resume solo combat. The timer's pause button does the same. |
| `Ctrl` + `←` / `→` | Halve or double solo combat speed, from 0.25× to 8×. |
| `Ctrl` + `↑` | Apply the resource cheat. |
| `Ctrl` + `Shift` + `↑` | As the Outpost, add 10,000 each of ammo, fuel, scrap, and research points, recruit two survivors, complete all Workshop research, and upgrade every Armory weapon to level 5. As the Hive, gain resources and unlock all evolutions. Advance one day for either side, with the advance applied at dawn during combat. |

### Touch controls

| Input | Action |
| --- | --- |
| Drag or pinch | Pan with one finger or zoom with two. |
| Tap | Open a building or chamber, inspect a mount or visible enemy, or place a selected trap. |
| **Recenter** | Return the camera to the outpost. |
| **Menu** | Open the in-game menu. |
| **Battle** | Open the night defense and resupply controls, including pause and speed in solo play. |
| **Finish** | Exit placement mode. |
