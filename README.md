`gpui-android-game-physics-lab` is a kitchen-sink demo of physics and 3D inside a [GPUI](https://www.gpui.rs) app on Android. It runs the same scenes on Rapier, Box2D, Box3D and Avian, renders 3D with Bevy, and shows what each one costs, for anyone deciding which of them to build a GPUI game or toy on. It is a proof of concept.

![2D pile with stats, the 2D machine lighting its bulb, a trophy truck turning during a recording and the 3D machine lighting its bulb on Android](docs/screens.png)

![Space, with a launch, gold on its way to a planet and a rival ship, on an Android emulator](docs/space.png)

![Flight, with the ship among rocks, before a planet and turning in open space, on an Android emulator](docs/flight.png)

![Siege with powder kegs going off, the ninth golf hole and a tower losing a block on an Android emulator](docs/games.png)

![Bridge builder, with a bridge being drawn, a truck on it, another that fell, and a lorry on a cable-stayed bridge](docs/bridges.png)

![A table under a crane's load in Construction, a wall under cannon fire, and a car and a catapult in Free build](docs/building.png)

![RC race with four trucks and a win, a machine of Chain reaction being built and running, and an 18-wheeler backing into a dock and a bay at night](docs/races.png)

![Elevators at noon, with its controls open, the lobby in the morning rush, the view from inside a car, the machine room and the building at night](docs/elevators.png)

![Crash, with a punched car whose door hangs open, a winch that tore a door off, a stack of cars under 20 tonnes, a pile-up, a wrecked nose up close and the damage report](docs/crash.png)

![Rolling a ball through the labyrinth, dice after a roll, marbles tossed in Fold, sand in the hourglass and the pinball table on an Android emulator](docs/toys.png)

# What It Does

- **Runs five engines**: Rapier and Box2D in 2D; Rapier, Box3D and Avian in 3D. Switching keeps the scene, so engines are easy to compare.
- **Twelve 3D games**, each on Rapier, Box3D or Avian, except RC race, which needs Rapier or Box3D:
  - **Siege**: knock pawns off eight castles with a cannon.
  - **Golf**: nine holes with ramps, water, sand and gates.
  - **Tower**: stack swinging blocks as high as you can.
  - **Space**: fly a ship built of bricks past two planets, shoot rocks to pieces and deliver the gold inside.
  - **Flight**: the same with depth. The camera follows the ship, which flies any way it likes.
  - **RC race**: three laps in a trophy truck against three others, on four dirt tracks with jumps and hairpins.
  - **Bridge builder**: cross nine rivers with road, wood, steel and cables, each on a budget. A truck finds out whether the bridge holds.
  - **Construction**: build a tower, a shelter or a bunker from wood, stone and steel within a budget, on ten levels. Then see whether it survives hail, a storm, cannon fire, a rockslide, a wrecking ball or an earthquake.
  - **Free build**: build cars, catapults, windmills or whatever else comes to mind from plain and moving parts, and let them loose.
  - **Chain reaction**: finish eighteen half-built machines with the parts on a shelf, then run them.
  - **Truck parking**: stand an 18-wheeler with a 53-foot trailer in ten bays, from a pull-through slot to a loading dock and a truck stop at night.
  - **Elevators**: run up to six lifts in a cut-open high-rise whose residents, office workers and guests live through a whole day. Leave it open or take on seven shifts.
- **Thirteen ways to wreck a car**, on Rapier, Box3D or Avian. An SUV, a sedan or a van bends, tears, sheds its wheels and breaks its windows where the forces are. Doors, hoods and hatches fly open, swing and tear off:
  - **Punch**, **Hammer** and **Cannon** hit it where you aimed with a tap, at three strengths.
  - **Wrecking ball** swings at the spot you tapped, or you pull it back by hand. A high swing tips a van over.
  - **Drop** lets go of it from 3, 6 or 12 meters, wheels down or on its nose, roof or side, over the ground, another car or posts.
  - **Crusher** presses it flat.
  - **Winch** hooks on where you tap and pulls with up to 30 tonnes, until a door comes off or the car comes apart.
  - **Stack** piles up five cars and lowers 20 tonnes on them.
  - **Pile-up** sends eight cars into a blocked road at up to 120 km/h.
  - **Grenade** blows up a hand grenade beside, on, under or inside it. Real peppers it with splinters, and Movie throws it over in a ball of fire.
  - **Road** is a street to drive along, where signs, mailboxes, bins, lamp posts, a hydrant and a bagel stand break off.
  - **Crash test** has a wall, a pole, an oncoming car and a parked one, and **Stunts** a jump, the end of a high deck and a yard full of all of it.

  A bar at the bottom rewinds the last 45 seconds to any moment, back and forth. Tap the car there to go up close. X-ray shows the structure and what gave, and Damage colors the panels by how far they bent. Car lists what broke and what that does: a leaking radiator overheats the engine, a bent wheel pulls to its side, torn metal cuts tires. Its Vehicle tab swaps the SUV for a sedan or a van, and switches to a light damage model for slow phones.
- **Five toys for what a phone can feel**. Tilt it to roll a ball through six mazes. Flick or shake it to throw five realistic dice up at you. Fold a foldable a little, fast, to toss marbles at a star. Turn it over to run an hourglass again. Play pinball with both thumbs, and shove the phone to nudge the table. All of them tick in the hand when things knock together. The first three run on Rapier, Box3D and Avian, the others on Rapier and Box2D.
- **Twenty-one scenes**: pile, a chain-reaction machine, pyramid, Galton board, chains, ragdolls, soft-body jelly, water and wind in 2D; pile, another machine, car, walker, robot arm, cloth, water, wind, pulleys, wrecking ball, dominoes and rope bridge in 3D.
- **Runs contraptions by themselves**: a hammer starts dominoes, and one thing leads to another through slides, gears, two spring launchers and a stack of crates, until a box is hit and a light bulb comes on. There is one machine in 2D, for Rapier and Box2D, which takes over half a minute, and one in 3D, for Rapier, Box3D and Avian, which takes under 20 seconds.
- **Shows what only some engines can do**: a scene that the current engine cannot run is dimmed, and tapping it opens an engine that can. The table under [How it Really Works](#how-it-really-works) lists who can do what.
- **Answers to touch**: grab and throw a body, pour in new ones, set off a blast that grows while you hold, or circle a 3D scene. Drive the car and the walker with a stick, and lead the robot arm by its hand. Pull or blast hard enough and chains snap, the wrecking ball comes off its cable and cloth rips.
- **Shows nerd stats**: frame-time graph and percentiles, how much of the phone's processor and GPU the app uses from 0 to 100%, physics and render time, contacts, joints, islands, dropped steps, memory and render size.
- **Tweaks everything live**: body count, gravity, bounce, friction, time scale, substeps, step rate, sleeping, zoom, 3D resolution, antialiasing and shadows.
- **Records and replays**: in Box3D, record up to a minute of any scene, watch it again and drag to any moment.
- **Updates itself**: the Android app offers new versions from GitHub Releases and installs them over the old one. Most updates download only what changed.
- **Draws the engine's view**: contact points, velocities, bounding boxes, and colors by speed or sleep.

# How It Works

- Pick 2D, 3D, Games, Toys or Crash, an engine and a scene, game or toy from the top of the screen.
- In Siege, pull back anywhere to aim and let go to fire. In Golf, pull back from the ball. Touch elsewhere to circle the course. In Tower, tap to let the block go. In Space, fly with the stick at the bottom left; the ship shoots by itself. In Flight, the same stick steers: up climbs, and arrows point to rocks, gold and the planet that pays for it. In RC race, push the stick up to drive and sideways to steer; a button puts the truck back on the track. In Bridge builder, drag from joint to joint to draw, tap a part to take it out, and press Test to send the truck across. In Construction and Free build, tap a part's button to add it, drag it into place and tap it to pick it up again; Test or Run lets go of everything, and Edit or Stop brings the build back. In Chain reaction, drag parts onto the pegboard, tap one to turn it or put it away, then tap Run to start the machine and Stop to change it. In Truck parking, steer with the left thumb, push GO or BRAKE with the right, choose R, N, D or P, and change the view with VIEW; on a computer the mouse or the arrow keys drive. In Elevators, tap a car and then a floor to send it, drag and pinch to look around, and open Controls to change the lifts, the building, the time and what goes wrong. The arrows at the bottom left change the level, and all of them are open from the start.
- In Crash, tap the car to aim at that spot, and press the white button to hit it. Move lets you drag the car elsewhere, and turn it by the yellow ring around it. Drag the bar at the bottom to go back and forth in time, play on from there, or press Live to return to now. While you look back, and in scenes with nothing to aim, a tap on the car goes up close and a tap beside it goes back. Drag to turn the eye, and pinch or scroll to zoom. In Road, Crash test and Stunts, push the stick up to drive, sideways to steer and down to brake and reverse; on a computer the arrow keys drive and Space is the handbrake. Slow motion begins just before something hits and can be turned off. Repair starts over.
- In the Labyrinth, the way you hold the phone at first is level; Reset learns it again. In Dice, flick the phone or a finger: the harder, the higher they fly. A tap rolls too. In Fold, a tap lifts the leaves on a phone that does not fold. In Pinball, tap to launch the ball. Where there is no motion sensor, as on a computer, drag to tilt the labyrinth and tap to turn the hourglass over.
- Choose Grab, Spawn or Blast at the bottom left, then touch the scene. Hold Blast for a bigger one: the ring shows what it will hit, and it goes off when you let go. In 3D, Grab circles the scene when it starts on empty space.
- In the Machine scenes, Reset runs them again. Touch a machine, blast it or pour bodies into it and it may well get stuck. Both hide the stats until you leave, because they cover the top.
- In Car, drive a Baja trophy truck with the stick at the bottom left. Up is the throttle wherever the truck faces, down brakes and then reverses, and left and right steer. Push the stick all the way up to jump the first ramp and smash through a wall of small crates. The stats hide to clear the road and the camera follows turns. Drive up one edge of a ramp to see the rear axle tilt. Stop, set Zoom to 1.65× in the tweak panel and drag on empty space to look around the truck.
- In Walker, the walker goes the way the stick points on the screen. In Box3D, Record starts a recording. It is at the bottom right in scenes with a stick and at the bottom left in the others.
- Pause, step once, reset, and open the stats or the tweak panel at the bottom right.

# How it Really Works

- Physics runs in fixed steps, 60 a second by default. A frame runs at most six; the rest are counted as dropped, so a slow phone gets slow motion instead of freezing.
- Changing the body count or restoring the defaults restarts the scene. Every other tweak applies to the running one.
- "Substeps" means solver iterations in Rapier and substeps in the other engines, so equal numbers are not equal work.
- On Android, Bevy draws into a texture on the same GPU device as GPUI and nothing is copied. The "Frame route" tweak switches to copying each frame through memory, to show what that costs.
- On the desktop each 3D frame is always copied, so 3D frame rates there are lower than the engines alone would allow.
- Avian runs in a Bevy world of its own without a renderer, so its physics time excludes drawing.
- The app stops drawing and simulating in the background.
- The Android app fetches a small file from this repository's latest release when it opens, when you tap Check for updates at the end of the tweak panel, and when you return to it more than 15 minutes after the last check. That is its only network use. It downloads a new version only after you tap Update, and checks its size, checksum and signer before installing it.
- An update from one of the last three versions downloads a patch of up to a few megabytes. If that fails, or for an older version, it downloads the whole app, about 26 MB. Patching needs about 240 MB of free space for a moment.
- The first update asks for Android's permission to install apps. Installing closes the app, and it does not reopen by itself.
- Each engine does these scenes with what it brings along:

  | Scene | Rapier | Box2D, Box3D | Avian |
  | :--- | :--- | :--- | :--- |
  | Jelly, cloth | Soft bodies | No | No |
  | Car | Hinges, ball joints, springs and motors | Box3D: hinges, ball joints, springs and motors | No |
  | Walker | Its character controller, which climbs steps | Box3D: basic mover, which does not | Basic mover, which does not |
  | Robot arm | Jointed links that cannot drift apart | No | No |
  | Water, wind | No | Built in | No |
  | Pulleys | No | No | A joint type written in this app |
  | Record and replay | No | Box3D | No |

  "No" means the engine has no such feature of its own. An app can still push bodies around itself to imitate water or wind. Avian needs the same for a car.
- Box2D can also record, but its Rust bindings offer no safe way to, so the app records in Box3D only.
- A recording runs beside the scene, which waits and goes on from where it was when the replay ends. Switching the scene or engine discards it.
- Nothing in the machines follows a script. The engines move every part, and the app adds five kinds of object that only react: a launcher pushes out its piston when something rests on it, a target switches on when something touches it, the belt in 2D runs as fast as its gear turns, and the hatches and the bulb wait for the target they are wired to. In 3D, marbles are too light to set off a target or a launcher.
- So a run can fail, as a real machine can. The one in 2D gets to the end from gravity 8, 30 steps a second and 2 substeps, with friction up to 0.8, but weaker gravity makes the launchers overshoot. The one in 3D needs gravity between 9 and 11, friction between 0.4 and 0.75 and, in Avian, no less than the default 4 substeps and 60 steps a second.
- The games leave all motion to the engines. The app fires the ball, slows it on grass and sand, throws what is near a bursting keg, turns the gates around and takes the shot or the score. So a shot does not end quite the same in each engine, and a result counts for all three.
- In Space, too, the engines carry out every move and collision. They have no planets that pull or ships that steer, so the app changes the speed of what flies: it adds the pull of both planets, the thrust of the ships and the magnet for gold, and keeps rocks from settling at a planet. It also decides what a shot breaks, and brings back on the other side what leaves the screen. A ship breaks when a knock changes its speed by more than 6.5 meters a second. Ships move on a flat plane, and only the picture rolls them into their turns.
- In Flight, bodies are free in all three directions. The app tells the engine how fast each ship should turn and move, and the engine does it, so a bump throws the ship off for a moment. It also steers ships clear of planets, turns them back 46 meters from the middle, and lets one break at 7.5 meters a second. A ship climbs or dives up to 69 degrees and cannot loop, so the horizon stays put.
- In Bridge builder, every part and every joint of a bridge is a body of its own on hinges. The engine reports the force in each joint, and the app removes the ones that bear too much for longer than a jolt. The engines do not agree to the percent, so a bridge that barely holds in one may fall in another.
- In RC race, the engine simulates all four trucks down to their suspension, and the rivals only hold a stick like yours. The app adds a stability aid to all four, which turns a truck where its front wheels point and keeps it upright, and puts a stranded truck back on the lane.
- In Construction, the engine moves every part and reports the load on every joint. The app snaps parts to a grid and cuts a joint that bears more than its material can. Free build does the same with joints twice as strong, and the app adds the push of jets, balloons and blasts. Builds, and the drawings in Bridge builder, stay on the phone between launches.
- In Chain reaction, the parts are only pictures while you plan. Run hands them to the engine, which moves the balls, dominoes and seesaws, while the app drives belts, fans, magnets and buckets.
- In Truck parking, the engine moves the tractor and the trailer as two bodies on one joint and handles every collision. The app works out the grip of 18 tires, the air brakes, the motor and the fifth wheel, and applies them as pushes.
- In Elevators, up to 2× speed the engine moves the cars, the counterweights and the pit buffers, and holds up the people and suitcases in one car. The app plans the trips, dispatches the cars and walks everybody else. Above 2× it moves the cars as well.
- In Crash, the car is not the engine's. The app has a solver of its own for it: 2,100 to 2,700 points of mass joined by 20,000 to 26,000 beams, with a stiff cabin, soft ends, an engine and a suspension. Each beam stretches, stays bent past its limit and snaps past the next. It takes 1,020 steps a second, and 3,060 in a collision. Some beams only pull or only push, so a door leans on its frame, turns on its hinges and stops at its strap. The body panels follow the points. The structure is tuned to fold as far as cars do in crash tests: into a wall at 56 km/h by about half a meter, with 40 g in a whole cabin. It is no substitute for one. The physics engine moves everything else, such as signs, barrels, crates, lost wheels and cannonballs, and the two push each other. The app moves the glove, the hammer, the wrecking ball, the press, the winch and the crane.
- Stack and Pile-up use a second, light model, which every other scene but Winch and Grenade can use as well. It moves a car as one stiff body and pushes in the points around a hit until they bear it. A whole pile-up then takes less work than one full car. Nothing but the wheels comes off.
- In Grenade, the push of the blast follows published figures for 200 g of TNT, and what stands in its way shields what is behind. Each of 1,500 splinters is traced through the panels, the windows, the tires and the radiator. Movie adds a throw that no hand grenade has.
- The car drives like a family SUV of about 2013. It weighs 1,620 kg and has a 2.5 liter engine, an automatic with six gears, and drive to the rear wheels when the front ones slip. It has anti-lock brakes, traction control and stability control. It gets to 100 km/h in 10 seconds, and stops from there in about 40 meters.
- Its windows are glass and not soft panels. A side window stays whole until it is bent, struck or torn from its frame, and then it falls to crumbs at once. The windshield cracks where it is hit and holds together, as laminated glass does.
- The toys pass the phone's accelerometer to the engine as its gravity, 100 times a second, so tilting, shaking and turning over are one thing. The ball and the dice fall faster than they should, because they stand for small ones. The app adds the throw of a flick and keeps the dice on the screen. The leaves in Fold and the flippers are bodies the app moves, which push what lies on them. The motion and hinge sensors run, and the screen stays on and keeps its orientation, only while a toy is open and not paused.
- No artwork ships with the dice. When they are first shown, the app computes their mesh with its round edges and drilled pips, the felt, the wood, and the room with a window that they reflect. To the engines they are plain cubes.
- The truck has a three-meter wheelbase. Each front wheel steers on a knuckle between two wishbones. Two lower trailing arms and two upper links locate the solid rear axle. The upper links angle inward to keep the axle centered as it tilts. The springs and dampers act on the lower arms. Both engines solve the joints between 18 moving bodies, with extra solver passes at low step rates. The bodywork and spare ride on the chassis and add no mass.
- The app gives the engines a hand in places: it knocks loose grains that wedge themselves in the neck of the hourglass, throws a die again that leans on another, and limits how fast a ball or marble flies.
- The best result of each game level stays on the phone until the app is uninstalled; the desktop app forgets it on closing. It counts only while gravity, sideways pull, bounce, friction and time scale are at their defaults.
- The 3D scenes are laid out in meters but look like models, which at real speed seem to move slowly. So two of their seconds pass in one on the screen, as they would for a model a quarter of the size, and a step rate of 60 Hz takes 120 steps a second. The car, the walker, Space, Flight, Crash and the toys run at real speed. The time scale tweak applies on top.
- Blasts in Box2D and Box3D use the engines' own explosions. For the other engines the app pushes each body itself.
- A chain or cable breaks at the joint that bears the most, by the force each engine reports. The engines disagree about a sudden jerk, so the same blast can snap a cable in one and not in another. At one substep Avian's cable breaks by itself. "Ropes and cloth tear" in the tweak panel turns all of it off.

It has run on an Android emulator and on macOS. It has not been measured on a phone, and there is no iOS build. Linux and Windows are untested.

The [interface glossary](glossary/site/entries.js) names every part of the screen, with a picture or clip of each. From a checkout, serve `glossary/site` over HTTP to browse it.

# Prerequisites

- The released APK needs only an arm64 device on Android 8 or newer
- To build: [Rust](https://rustup.rs) 1.98 or newer
- To build for Android: also the Android SDK with build tools and a platform, the NDK, JDK 11 or newer, [`just`](https://just.systems) and `jq`

# Installation

Desktop:

```sh
cargo install --locked --git https://github.com/alexgorbatchev/gpui-android-game-physics-lab
```

Android: open the [latest release](https://github.com/alexgorbatchev/gpui-android-game-physics-lab/releases/latest) on the phone and install the APK. Later versions arrive in the app.

Android, built from a checkout, with the serial that `adb devices` shows. Android will not replace a released copy with your own build, or the other way round, because the signers differ:

```sh
git clone https://github.com/alexgorbatchev/gpui-android-game-physics-lab
cd gpui-android-game-physics-lab
just setup build
just install emulator-5554
```

# Quick Start

Open the desktop app on a particular engine and scene:

```sh
gpui-android-game-physics-lab box3d wrecking
```

# Configuration

| Argument | Values | Default |
| :--- | :--- | :--- |
| Engine | `rapier2d`, `box2d`, `rapier3d`, `box3d`, `avian3d` | `rapier2d` |
| Scene, 2D | `pile`, `machine`, `pyramid`, `galton`, `chains`, `ragdolls`, `jelly` (Rapier), `tank` and `breeze` (Box2D) | `pile` |
| Scene, 3D | `heap`, `contraption`, `wrecking`, `dominoes`, `bridge`, `walker`, `car` (Rapier, Box3D), `arm` and `cloth` (Rapier), `pool` and `flags` (Box3D), `pulleys` (Avian) | `heap` |
| Game | `siege`, `golf`, `tower`, `space`, `flight`, `span` (Bridge builder), `construction`, `workshop` (Free build), `gadgets` (Chain reaction), `parking`, `elevators` (Rapier, Box3D, Avian), `race` (Rapier, Box3D) | |
| Crash | `punch`, `swing` (Wrecking ball), `hammer`, `cannon`, `drop`, `crusher`, `winch`, `stack`, `pileup` (Pile-up), `grenade`, `street` (Road), `crash` (Crash test), `stunts` (Rapier, Box3D, Avian) | |
| Toy | `labyrinth`, `dice`, `fold` (Rapier, Box3D, Avian), `hourglass`, `pinball` (Rapier, Box2D) | |

Everything else is in the tweak panel and returns to its defaults when the app restarts.

# Credits

- [GPUI](https://www.gpui.rs) through the `gpui-pre` crates. `vendor/gpui-pre-wgpu` is a modified copy of its renderer, under [Apache-2.0](vendor/gpui-pre-wgpu/LICENSE-APACHE).
- [Rapier](https://rapier.rs), [Box2D and Box3D](https://box2d.org) through `boxdd` and `boxddd`, [Avian](https://github.com/avianphysics/avian) and [Bevy](https://bevy.org).
- [Ely GPUI Components](https://github.com/ELY-Open-Source/Ely-GPUI-Components) for the controls.
- [Deux Chevaux](https://github.com/markldn/deux-chevaux) by markldn, whose soft-body car the solver in `src/crumple` is ported from, under [MIT](src/crumple/LICENSE-DEUX-CHEVAUX).
- [threepipe](https://github.com/repalash/threepipe) by Palash Bansal, whose vehicle damage the light model in `src/crumple/light.rs` is based on, under [Apache-2.0](src/crumple/LICENSE-THREEPIPE).
- ["Hyundai ix35 (Tucson)"](https://sketchfab.com/3d-models/e239ad27c5854f4189fe467ffb1ec303), ["Kia Optima (K5)"](https://sketchfab.com/3d-models/kia-optima-k5-a50e6423aa49488bb1e6936979884748) and ["Mercedes-Benz Sprinter"](https://sketchfab.com/3d-models/mercedes-benz-sprinter-152f62800be34652af0545487129ca2e) by savelliy07, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [What was changed](assets/car/README.md).

# License

[MIT](LICENSE), except `vendor/gpui-pre-wgpu`, which is Apache-2.0, and the car model in `assets/car`, which is CC BY 4.0.
