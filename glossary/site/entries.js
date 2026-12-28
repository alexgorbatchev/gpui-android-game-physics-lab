// Codes are permanent. Requests, links and media files all refer to them.
export const title = "Physics Lab Glossary";
export const intro =
  "Use a name or code to ask for changes, like “Make N01 narrower.” Each example lists what you can adjust.";
export const app = { name: "Physics Lab", href: "https://github.com/alexgorbatchev/gpui-android-game-physics-lab" };

// The part of the interface each example shows, in CSS pixels. A phone's full width.
export const size = { width: 412, height: 248 };

// The first letter of each code selects its group.
export const groups = {
  B: "Bars",
  S: "Scenes",
  G: "Gestures",
  M: "Marks",
  P: "Play",
  R: "Recording",
  N: "Nerd stats",
  T: "Tweaks",
  U: "Updates",
};

// Codes of removed entries. Never give one to something else.
export const retired = [];

const short = "In a low window";

export const entries = [
  {
    code: "B01",
    name: "Header",
    description:
      "A single compact row above the scene. The left button shows the current category and scene and opens the scene picker; the right strip switches physics engines without clipping. On a phone it starts below the status bar.",
    adjustments: [["Rows", "One row with a dropdown scene menu, leaving more vertical space for the simulation."]],
    keywords: "top bar navigation menu",
  },
  {
    code: "B02",
    name: "Dimension switch",
    description:
      "2D, 3D, Games, Toys and Crash evenly spaced across the top of the scene picker sheet. Switching tabs lets you browse another category without interrupting the running scene until you pick one.",
    adjustments: [["Browsing", "Previewing tabs leaves the active simulation running until a scene tile is tapped."]],
    keywords: "2d 3d games toys crash tab space toggle mode flat solid",
  },
  {
    code: "B03",
    name: "Engine picker",
    description:
      "The physics engines for the current dimension on the right side of the header: Rapier and Box2D in 2D; Rapier, Box3D and Avian in 3D, Games and Crash. Every engine label stays fully visible at once. Switching restarts the scene on the chosen engine.",
    adjustments: [
      ["Width", "Fits all engine names on one row with zero horizontal clipping."],
      ["Switching", "Restarts the scene; it could wait for a reset."],
    ],
    keywords: "rapier box2d box3d avian physics backend",
  },
  {
    code: "B04",
    name: "Scene picker",
    description:
      "An overlay sheet opened from the header button, with full-width category tabs and a two-column grid of scenes grouped by kind. The active scene is highlighted in blue, and tapping any scene switches immediately and closes the sheet.",
    adjustments: [
      ["Layout", "Two-column grid inside an overlay sheet so all scenes in a category are scannable at a glance."],
      ["Grouping", "Games and Crash split into two labeled groups for faster scanning."],
    ],
    keywords: "tabs strip menu drawer sheet grid pile machine pyramid galton chains ragdolls jelly water wind car walker robot arm demo list",
  },
  {
    code: "B05",
    name: "Selected segment",
    description:
      "The lighter plate and bold text that mark the current choice in every strip of choices: dimension, engine, scene, tool and some tweaks.",
    adjustments: [
      ["Contrast", "A plate slightly lighter than the strip; it could take the accent color."],
      ["Shape", "Rounded inside the strip; it could be an underline."],
    ],
    keywords: "active tab highlight pill segmented control chosen",
  },
  {
    code: "B06",
    name: "Toolbar",
    description:
      "The row below the scene, with the tool picker on the left and five icon buttons on the right. On a phone it ends above the navigation bar.",
    adjustments: [
      ["Arrangement", "Tools at the left and buttons at the right; it could be the other way round for a left thumb."],
      ["Button size", "A fingertip each; larger ones would leave the tool names less room."],
    ],
    keywords: "bottom bar footer controls dock",
  },
  {
    code: "B07",
    name: "Tool picker",
    description:
      "Grab, Spawn and Blast at the bottom left. It decides what a touch on the scene does.",
    adjustments: [
      ["Labels", "Words; icons would leave room for a fourth tool."],
      ["First tool", "Grab when the app opens; it could remember the last one."],
    ],
    keywords: "grab spawn blast mode finger touch action",
  },
  {
    code: "B08",
    name: "Playback buttons",
    description:
      "Pause, step once and reset. Stepping pauses the scene and moves it by one physics step; reset builds it again from the start.",
    adjustments: [
      ["Step size", "One physics step a press; holding the button could run on slowly."],
      ["Set", "Three buttons; a slow-motion button could join them."],
    ],
    keywords: "pause play stop restart transport step reset",
  },
  {
    code: "B09",
    name: "Paused state",
    description:
      "While the scene stands still, the pause button turns into a run button. Nothing else on the screen says so.",
    adjustments: [
      ["Emphasis", "Only the icon changes; the scene could also dim or say Paused."],
      ["Leaving", "Stays paused through a reset; a reset could start it running."],
    ],
    keywords: "run play frozen stopped resume",
  },
  {
    code: "B10",
    name: "Panel buttons",
    description:
      "The last two buttons of the toolbar open the nerd stats and the tweak panel. Each has a lighter plate while its panel is open.",
    adjustments: [
      ["Lit state", "A lighter plate, as on a selected segment; the icon could take a color instead."],
      ["Panels", "Both can be open at once; opening one could close the other."],
    ],
    keywords: "stats tweaks toggle settings activity sliders on lit",
  },
  {
    code: "B11",
    name: "Button tooltip",
    description:
      "The name of an icon button, shown when a mouse rests on it. Touch screens never show it.",
    adjustments: [["Reach", "Only a mouse brings it up; a long press could on a phone."]],
    keywords: "hint hover label help",
  },
  {
    code: "B12",
    name: "Dimmed choice",
    description:
      "A scene or engine in fainter text. The engine in use cannot run that scene. A tap on such a scene switches to an engine that can.",
    adjustments: [
      ["Strength", "Three fifths as bright as the others; it could also carry a small mark."],
      ["Tap", "Switches the engine without asking; it could explain why first."],
    ],
    keywords: "disabled gray faint unsupported unavailable missing feature",
  },
  {
    code: "S01",
    name: "Flat scene",
    description:
      "A 2D scene as it fills the screen between the bars. The arena is always 10 meters wide and as tall as the screen allows.",
    adjustments: [
      ["Scale", "The arena is as wide as the screen; a wider one would make bodies smaller."],
      ["Bodies", "Flat colors without outlines; an outline would separate touching bodies of one color."],
    ],
    keywords: "2d pile view canvas stage arena area bodies",
  },
  {
    code: "S02",
    name: "Solid scene",
    description:
      "A 3D scene as it fills the screen between the bars, with a gray platform, one light and shadows. The platform sits in the lower half, clear of the stats.",
    adjustments: [
      ["Starting view", "From above and to one side; it could start lower or closer."],
      ["Light", "One light with shadows; a second could soften them."],
      ["Ground", "A plain gray platform; it could have a grid to show distance."],
    ],
    keywords: "3d view canvas stage bevy platform ground floor camera",
  },
  {
    code: "S03",
    name: "Spoke",
    description: "The dark line from the middle of a 2D ball to its edge. It shows how the ball turns.",
    adjustments: [
      ["Length", "Almost to the edge; a short tick at the edge would show the same."],
      ["Shapes", "Balls only; other shapes show their turn by their corners."],
    ],
    keywords: "ball circle radius line rotation spin",
  },
  {
    code: "S04",
    name: "Pyramid",
    description: "A wall of 2D bricks that narrows to one at the top, each row in one of six colors.",
    adjustments: [
      ["Height", "Grows with the Bodies tweak up to a limit; it could always fill the screen."],
      ["Colors", "One for each row; each brick could have its own."],
    ],
    keywords: "bricks stack triangle 2d",
    note: short,
  },
  {
    code: "S05",
    name: "Galton board",
    description: "Balls fall through rows of fixed pegs and gather in the bins below.",
    adjustments: [
      ["Pegs", "Evenly spaced across the arena; closer ones would spread the balls more."],
      ["Bins", "Open at the bottom, so balls fall out and start again; they could fill up instead."],
    ],
    keywords: "galton pegs bins pachinko plinko bean machine 2d",
  },
  {
    code: "S06",
    name: "Chains",
    description: "Ropes of linked capsules with a weight at the end. They start strung out sideways and swing down.",
    adjustments: [
      ["Start", "Strung out sideways, so they swing; they could hang still until touched."],
      ["Ends", "A ball on each; the ropes could end in different shapes."],
    ],
    keywords: "rope pendulum links swing 2d",
    note: short,
  },
  {
    code: "S07",
    name: "Ragdolls",
    description: "Jointed figures, each in one color, that drop and fold on the floor.",
    adjustments: [
      ["Joints", "They bend only as far as limbs do; looser ones would flop more."],
      ["Color", "One for each figure; head, body and limbs could differ."],
    ],
    keywords: "people figures dolls limbs joints 2d",
    note: short,
  },
  {
    code: "S08",
    name: "Jelly",
    description: "Soft round bodies that squash under each other, with a few rigid ones among them. Only Rapier has it.",
    adjustments: [
      ["Softness", "They sag under their own weight; stiffer ones would keep their shape."],
      ["Mix", "Small rigid bodies lie between them; it could be soft ones only."],
    ],
    keywords: "soft body blob squishy slime 2d",
    note: short,
  },
  {
    code: "S09",
    name: "3D pile",
    description: "Balls, boxes and capsules that pour onto the platform. The scene picker calls it Pile.",
    adjustments: [
      ["Shapes", "Balls, boxes and capsules in equal parts; it could add other solids."],
      ["Pour", "One loose column over the middle; it could rain over the whole platform."],
    ],
    keywords: "heap pile balls boxes capsules",
    note: short,
  },
  {
    code: "S10",
    name: "Wrecking ball",
    description: "A heavy yellow ball on a cable swings through a brick wall.",
    adjustments: [
      ["Swing", "It starts far back on its own; it could wait for a push."],
      ["Wall", "Straight and one brick thick; it could be a tower."],
    ],
    keywords: "demolition wall bricks cable pendulum 3d",
    clip: true,
    note: short,
  },
  {
    code: "S11",
    name: "Dominoes",
    description: "A spiral of tiles that a rolling ball sets off from the inside.",
    adjustments: [
      ["Path", "A spiral from the middle outward; it could be a line or a branching track."],
      ["Colors", "Bands of tiles in turn; one ramp would show how far the wave got."],
    ],
    keywords: "domino spiral tiles chain reaction 3d",
    note: short,
  },
  {
    code: "S12",
    name: "Rope bridge",
    description: "Planks strung between two towers, with bodies falling onto them. The scene picker calls it Bridge.",
    adjustments: [
      ["Load", "Bodies fall on it at the start; it could stay empty until something is poured."],
      ["Strength", "It never breaks; it could tear as chains and cloth do."],
    ],
    keywords: "bridge planks towers suspension 3d",
    note: short,
  },
  {
    code: "S13",
    name: "Starting notice",
    description:
      "“Starting Bevy…” in the middle of an empty scene, the first time 3D opens. The same place says so when the device cannot render 3D.",
    adjustments: [["Progress", "Text alone; a spinner could show that it is still working."]],
    keywords: "loading bevy splash wait error no gpu",
  },
  {
    code: "S14",
    name: "Cloth",
    description:
      "A red sheet that hangs from a frame, with bodies on both sides to throw at it. Only Rapier has it.",
    adjustments: [
      ["Hanging", "Held along its whole top edge; two corners would let it fold."],
      ["Look", "One plain color; a pattern would show the stretch."],
    ],
    keywords: "sheet curtain fabric flag soft body 3d",
    note: short,
  },
  {
    code: "S15",
    name: "Water tank",
    description:
      "Light and heavy bodies in a 2D tank half full of water, with a plank adrift. Light ones float and heavy ones sink. The scene picker calls it Water, and only Box2D has it.",
    adjustments: [
      ["Colors", "Color tells how heavy a body is; size could do that instead."],
      ["Surface", "A flat line; it could ripple where bodies fall in."],
    ],
    keywords: "float sink buoyancy liquid swim density 2d",
    note: short,
  },
  {
    code: "S16",
    name: "Windy yard",
    description:
      "Three 2D flags in gusts that turn from side to side, with loose bodies that blow about. The scene picker calls it Wind, and only Box2D has it.",
    adjustments: [
      ["Gusts", "They turn about every six seconds; a slider could set them."],
      ["Air", "Nothing shows the wind itself; faint streaks could."],
    ],
    keywords: "flag wind blow gust drag 2d",
    note: short,
  },
  {
    code: "S17",
    name: "Car",
    description:
      "A Baja trophy truck with a three-meter wheelbase. Go straight at full throttle to jump the first ramp and hit a wall of small crates. Drive up one edge of a ramp to see the four-link rear axle tilt under the bed. The front wheels ride on independent double wishbones. The stats hide to clear the road and the camera follows turns. Stop to circle the truck with a finger. It rights itself if it lands on its roof. Rapier and Box3D have it.",
    adjustments: [
      ["Camera", "Comes around behind the car a little late in a turn; it could stay stiffer or lag more."],
      ["Course", "Three ramps and two walls of crates. The Bodies tweak sets how many crates they share."],
    ],
    keywords: "vehicle trophy truck baja drive wheels tires suspension shocks axle four-link wishbones ramp crates 3d",
    note: "Parked at 1.65× zoom",
  },
  {
    code: "S18",
    name: "Walker",
    description:
      "A capsule with eyes to walk up a slope, onto a deck and into crates. Rapier climbs the stairs; Box3D and Avian stop at the first step and need the slope.",
    adjustments: [
      ["Figure", "A plain capsule; it could be a jointed figure."],
      ["Stairs", "Tall steps that only Rapier climbs; lower ones would let every engine up."],
    ],
    keywords: "character controller player stairs steps slope walk 3d",
    note: short,
  },
  {
    code: "S19",
    name: "Robot arm",
    description:
      "A jointed arm that sweeps around its base and knocks over towers of boxes. A finger on its hand leads it. Only Rapier has it.",
    adjustments: [
      ["Path", "A wavy ring around the base; it could pick up boxes instead."],
      ["Strength", "It pushes boxes aside with ease; a weaker one would strain."],
    ],
    keywords: "multibody inverse kinematics linked chain industrial hand reach 3d",
    note: short,
  },
  {
    code: "S20",
    name: "Pool",
    description:
      "A pool in the 3D platform with floating and sinking bodies and a raft. The scene picker calls it Water, and only Box3D has it.",
    adjustments: [
      ["Water", "A see-through blue block; it could have waves."],
      ["Raft", "One, drifting freely; it could be moored in the middle."],
    ],
    keywords: "float sink buoyancy liquid swim water raft 3d",
    note: short,
  },
  {
    code: "S21",
    name: "Flagpoles",
    description:
      "Three flags of hinged slats that stream in a wind that swells and turns, while loose bodies roll with it. The scene picker calls it Wind, and only Box3D has it.",
    adjustments: [
      ["Flags", "Stiff slats side by side; smaller ones would look more like cloth."],
      ["Wind", "It swells and turns by itself; a slider could set it."],
    ],
    keywords: "flag wind blow gust drag 3d",
    note: short,
  },
  {
    code: "S22",
    name: "Pulleys",
    description:
      "Pairs of weights on ropes over a beam. The heavier one sinks and lifts the other. Only Avian has it, because it takes a joint of our own making.",
    adjustments: [
      ["Weights", "The heavier box is slightly larger; the gap could be wider for a faster start."],
      ["Rope", "Plain gray lines; they could show how hard they are pulled."],
    ],
    keywords: "custom constraint joint rope weight elevator seesaw 3d",
    note: short,
  },
  {
    code: "S23",
    name: "Machine",
    description:
      "A contraption that runs by itself, each part setting off the next: a hammer, dominoes, a bucket on pulleys, marbles on a mill, gears, a belt, two spring launchers, crates, a hatch and steps, until a domino hits the box that lights the bulb. A run takes a little over half a minute, and nothing in it is timed. Opening it hides the stats, which cover its top, until you leave. Rapier and Box2D have it.",
    adjustments: [
      ["Repeat", "It stops once the bulb is lit, until Reset; it could start over by itself."],
      ["Marbles", "The Bodies tweak sets how many wait at the top, from 14 to 48."],
      ["Stats", "Hidden here at first; they could move to a corner that is free."],
    ],
    keywords:
      "incredible contraption rube goldberg chain reaction gears belt launcher spring marbles dominoes crates target switch hatch light bulb 2d",
    clip: true,
  },
  {
    code: "S24",
    name: "Machine in 3D",
    description:
      "The second contraption, with the same rules: a hammer, dominoes on a winding stair, a ball down a spiral slide, a launcher and its target, marbles through a trapdoor onto a mill, gears that push a ball onto rails, a second launcher, crates, another slide and dominoes that grow, until the last one hits the box that lights the bulb. A run takes a little under 20 seconds. Glass shows the marbles and keeps them in. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Eye", "It starts where all of the machine fits; it could follow what moves."],
      ["Marbles", "The Bodies tweak sets how many wait over the trapdoor, from 20 to 60."],
      ["Bulb", "It lights what stands around it; it could be brighter or warmer."],
    ],
    keywords:
      "incredible contraption rube goldberg chain reaction spiral slide helter skelter rails gears mill launcher marbles pins pachinko dominoes crates target switch trapdoor hatch glass light bulb 3d",
    clip: true,
  },
  {
    code: "S25",
    name: "Siege",
    description:
      "A game of eight levels. Pull back anywhere to turn the cannon, let go to fire, and knock every pawn off its feet before the shots run out. Kegs that are knocked hard go off and throw what is near them. Fewer shots earn more stars. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Shots", "Three more than a good player needs; fewer would make it harder."],
      ["Kegs", "Go off one after another within half a second; they could burn longer first."],
      ["Fallen pawns", "Turn gray and stay where they fall; they could disappear."],
    ],
    keywords: "game cannon ball shoot castle blocks knock down powder keg explosion angry birds catapult 3d",
    clip: true,
  },
  {
    code: "S26",
    name: "Golf",
    description:
      "Mini golf on nine holes with ramps, sand, water, bumpers and gates that slide. Pull back from the ball and let go to play it. The eye follows the ball. Water costs a stroke, and five strokes over par end the hole. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Eye", "Follows the ball and keeps the hole in view where it can; it could stay still."],
      ["Longest stroke", "Crosses a whole course; a shorter one would be easier to judge."],
      ["Hole", "Square, because every engine has boxes; a round one would need a finer shape."],
    ],
    keywords: "game mini golf putt ball hole flag course par stroke ramp water sand bunker gate bumper 3d",
    clip: true,
  },
  {
    code: "S27",
    name: "Tower",
    description:
      "A game without an end. A block swings from a crane, and a tap anywhere lets it go. Each block that stays on the tower is a point, or two if it lands in the middle. What hangs over makes the next one smaller, and the third block that falls ends the game. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Swing", "Gets faster with every few blocks; it could get wider instead."],
      ["Middle", "Within 14 centimeters counts; more would be kinder."],
      ["Lives", "Three; one would be stricter."],
    ],
    keywords: "game stack blocks crane swing drop tap perfect height balance 3d",
    clip: true,
  },
  {
    code: "S28",
    name: "Space",
    description:
      "A game without an end. A ship built of bricks takes off from a pad and flies past two planets, whose pull bends every path. It shoots rocks to pieces by itself while the finger steers. Some rocks hold gold, which pays off at the planet whose sign shines. What leaves the screen comes back on the other side. All of it moves on one flat plane, but the ships are drawn at an angle and roll into their turns, so their sides show. A red ship flies itself, a saucer takes loose gold, and a comet breaks all in its way. A hard knock breaks a ship, and the third one lost ends the game. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Knock", "A bump under 6.5 meters a second does no harm; the limit could be higher for younger players."],
      ["Pull", "Bends paths a little; the Gravity tweak makes the planets pull harder."],
      ["Red ship", "Goes after rocks away from the player; it could be left out."],
      ["Bank", "Rolls up to 60 degrees in a sharp turn; less would look calmer."],
    ],
    keywords:
      "game asteroids rocks spaceship bricks planet gravity comet saucer ufo gold launch pad tower shoot stars galaxy bank tilt roll 3d",
    clip: true,
  },
  {
    code: "S29",
    name: "Flight",
    description:
      "Space with depth, and a game without an end. The eye follows close behind the ship, which flies up, down and to any side between the two planets. It shoots by itself at what is nearly ahead. Arrows show where rocks, gold and the saucer are, and which planet pays for the gold. The ship flies on slowly when the finger lifts, steers clear of planets by itself and turns back at the edge. A hard knock breaks it, and the third one lost ends the game. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Up and down", "Dragging up climbs; it could be the other way round, as in a plane."],
      ["Horizon", "Stays nearly level and the ship cannot loop; free rolling would be harder to follow."],
      ["Speed", "Fixed, and slower without a finger; a second finger could make it faster."],
      ["Aim", "Shoots at what is within about 10 degrees of the nose; less help would be harder."],
    ],
    keywords:
      "game space free flight chase camera third person spaceship asteroids rocks planet gold saucer comet shoot stars depth 3d",
    clip: true,
  },
  {
    code: "S30",
    name: "Labyrinth",
    description:
      "A toy with six levels. Tilting the phone rolls a steel ball through a maze whose dead ends have holes, and the best time counts. The way the phone is held at first is level. The tray leans a little with the phone, as if it had depth, and the phone ticks when the ball hits a wall. Without a motion sensor, dragging tilts the maze. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Level", "Learned once the phone is held still at the start; it could be flat on a table instead."],
      ["Fall", "Puts the ball back at the start; it could go back to the last corner."],
      ["Lean", "The tray leans about 9 degrees at most; none would be calmer."],
    ],
    keywords: "toy maze marble ball tilt accelerometer motion sensor hole goal level time wood haptic 3d",
    clip: true,
  },
  {
    code: "S31",
    name: "Dice",
    description:
      "A toy with five dice in a tray. They look like polished ivory ones, with round edges, drilled black pips and a red one, on green felt in a walnut tray, and reflect a window. Flicking the phone or a finger throws them up toward the eye, the harder the higher, up to about half the way. Shaking or a tap rolls them too. Once they lie still, the line at the top shows their total, and the strip at the bottom names a pair, a straight, a full house and the like. A die that leans on another is thrown again. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Count", "Five; the player could choose."],
      ["Material", "Opaque ivory; they could be clear red casino dice with sharp edges."],
      ["Shake", "A firm one rolls them; a softer one could do."],
      ["Height", "The hardest flick makes them look twice as large as on the felt; higher would fill the screen."],
      ["Keep", "Every roll takes all five; a tap could hold one back."],
    ],
    keywords: "toy dice roll shake flick toss throw height random total pair straight full house yahtzee accelerometer haptic 3d",
    clip: true,
  },
  {
    code: "S32",
    name: "Fold",
    description:
      "A toy for phones that fold. Two leaves with marbles on them move as the halves of the phone do, so folding it a little and fast tosses the marbles at a star. Each star is a point, and a round lasts 45 seconds from the first move. On a phone that does not fold, or on its outer screen, a tap lifts the leaves. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Gain", "The leaves move 1.6 times as far as the halves; more would ask less of the hinge."],
      ["Star", "Hangs higher with every point; it could also move."],
      ["Round", "45 seconds; it could go on without an end."],
    ],
    keywords: "toy foldable hinge angle book flap fling toss marbles star catch bounce 3d",
    clip: true,
  },
  {
    code: "S33",
    name: "Hourglass",
    description:
      "A toy with 460 grains of sand that fall the way the phone is really held. Turning the phone over runs it again, holding it aslant piles the sand to one side, and laying it flat stops it. The phone ticks as grains pass the neck. The line at the top shows how long the sand has run and how much of it is through. Without a motion sensor, a tap turns the glass over. Rapier and Box2D have it.",
    adjustments: [
      ["Time", "About 24 seconds on a tall screen and 15 on a wide one; a narrower neck would take longer and jam more."],
      ["Grains", "460; more would look finer and cost more."],
    ],
    keywords: "toy sand timer egg timer grains neck glass turn over upside down gravity accelerometer haptic 2d",
    clip: true,
  },
  {
    code: "S34",
    name: "Pinball",
    description:
      "A toy with three balls. A thumb on the left or right half of the scene lifts the flipper on that side, and both work at once. Bumpers and slings throw the ball back for points, and lighting the three lamps at the top pays 1000. A shove of the phone nudges the table. Rapier and Box2D have it.",
    adjustments: [
      ["Balls", "Three; one more for a high score is a common reward."],
      ["Nudge", "Free; a real table tilts and ends the ball when shoved too hard."],
      ["Launch", "A tap, always about as hard; it could be pulled back like a spring."],
    ],
    keywords: "toy arcade flipper bumper sling lamp nudge multitouch two thumbs points ball high score 2d",
    clip: true,
  },
  {
    code: "S35",
    name: "RC race",
    description:
      "Three laps of a dirt track against three other trophy trucks, on four tracks with jumps, rollers and hairpins. The stick drives, and the race starts when the lamps over the line turn green. The rivals have the same truck and a stick of their own: they follow a racing line, go around whoever is slower, and slip up now and then. Only the lane counts, so nobody gains by cutting across. A truck that ends up on its roof or off the track goes back on it, or at once with the button. The place at the finish gives the stars, and the race time is the record. Rapier and Box3D have it.",
    adjustments: [
      ["Rivals", "Drive at about two thirds to four fifths of the best speed, faster on each track; they could be slower still for younger players."],
      ["Handling", "The truck is helped to hold its line and to stay on its wheels; less help would let it slide and tip."],
      ["Laps", "Three, which takes one to two minutes; two would do on the long tracks."],
      ["Grid", "The player starts last; a win could move the next start further ahead."],
      ["Camera", "Looks ahead along the lane from behind the truck and draws back with speed; higher up would show more of the turn after next."],
    ],
    keywords: "game race car truck baja trophy rc track dirt lap rivals opponents jump hairpin start lamps stick drive 3d",
    clip: true,
  },
  {
    code: "S36",
    name: "Bridge builder",
    description:
      "A game with nine levels. A finger draws road, wood, steel and cables from joint to joint, seen from the side, and one drawing makes both sides of the bridge. Test lets go of everything and sends a truck across. Every part shows its load from green to red, and a joint that bears too much breaks. Edit returns to the drawing. The cheaper the bridge, the more stars. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Strength", "Steel bears three times as much as wood; a smaller gap would make wood more useful."],
      ["Budget", "Leaves about a third to spare over a sound bridge; less would be harder."],
      ["Truck", "Drives by itself; a button could hold the throttle."],
      ["Water", "What falls in sinks; it could float or splash."],
    ],
    keywords: "game build truss beam road wood steel cable truck lorry river budget cost stress load break pier pylon boat 3d",
    clip: true,
  },
  {
    code: "S37",
    name: "Construction",
    description:
      "Ten levels of building in 3D, each with a goal and a budget. Parts of wood, stone and steel snap to each other and hold where they touch, until something pulls too hard. Drag a part to place it, tap one to pick it up again. Test brings on the trial, such as hail, a cannon, an earthquake or a wrecking ball, and Edit brings the plan back with a red cross where it broke first. What costs little earns up to three stars. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Grid", "Steps of 25 centimeters; finer ones would allow more and be harder to hit."],
      ["Finger", "The part floats 62 points above it; it could float higher or stay under it."],
      ["Trials", "Begin at once and last until the time is up; they could be shown once before anything is built."],
      ["Strength", "Joints break where the parts are weak; the most strained ones could change color first."],
    ],
    keywords: "game build house block beam post plank wall wedge wood stone steel budget earthquake wrecking ball cannon storm figure globe 3d",
    clip: true,
  },
  {
    code: "S38",
    name: "Free build",
    description:
      "Building without a goal or a budget. Besides plain parts there are wheels, drives, hinges, motors, pistons, springs, jets, balloons, ropes and bombs. Run lets the build loose, with buttons for whatever it can do. Drag anything to pull at it, or switch to Blast and tap. Stop brings the build back. A car, a catapult, a tower and a windmill are there to start from, and four slots keep what the player makes. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Buttons", "All wheels, motors, pistons and jets work together; each could have a button of its own."],
      ["Strength", "Joints bear twice what they do in Construction; more would make machines harder to break."],
      ["Slots", "Four, saved after every change; they could have names."],
    ],
    keywords: "game sandbox build car catapult windmill tower wheel hinge motor piston spring jet balloon rope bomb save slot 3d",
    clip: true,
  },
  {
    code: "S39",
    name: "Chain reaction",
    description:
      "A game with eighteen levels. Half a machine hangs on a pegboard, and the missing parts lie on a shelf, below it on a phone and beside it on a wide screen. A finger drags them to the board, where dots show the free places, and a tap chooses a part to turn or put away. Run starts the machine and Stop puts everything back. The player's parts are red; what hung there from the start is gray or a color of its own, and cannot be moved. Some levels have a second row in front of the first. Few parts and few runs earn three stars, and a hint is on offer after two failed runs. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Grid", "Half a meter; a finer one would allow more answers and harder aim."],
      ["Lift", "A part hangs 58 points above the finger; less would feel closer to it."],
      ["Stars", "One goes for parts that were not needed, one for a hint or more than four runs."],
      ["Hint", "Shows where one part goes, after two failed runs; it could be there from the start."],
    ],
    keywords:
      "game puzzle machine contraption pegboard shelf parts ramp chute dominoes seesaw trampoline spring conveyor belt fan buckets burner magnet passage run stop hint stars 3d",
    clip: true,
  },
  {
    code: "S40",
    name: "Truck parking",
    description:
      "A game with ten yards, from a pull-through slot to a loading dock between parked trailers and a truck stop at night. The left thumb turns the steering wheel, which stays where it is left until a tap on its middle straightens it, and the right thumb pushes GO or BRAKE. R, N, D and P are the gears. The bow above the wheel shows how far the front wheels have followed it. The bay's lines turn green when the trailer stands right and red when it is over one; P then sets the brake and ends the level. Cones, touches, jackknifes and more than two pull-ups cost penalty points, and more than 12 of them, or one hard hit, fail the level. VIEW changes between the yard, straight above, over the trailer's tail and along its side. A finger elsewhere turns the eye, and two bring it nearer. With a mouse GO stays where it is left, and the arrow keys drive as well.",
    adjustments: [
      ["Tolerance", "45 cm to the side and 3.4°; 20 cm and 1.2° for three stars."],
      ["Wheel", "1.4 turns to either side; a real truck takes about two and a half."],
      ["Free pull-ups", "Two, as on some driving tests."],
      ["Eye", "Keeps the map's direction; it could turn with the truck instead."],
    ],
    keywords: "game semi 18-wheeler tractor trailer jackknife reverse back up dock bay steering wheel pedals gears mirror cones multitouch two thumbs keyboard 3d",
    clip: true,
  },
  {
    code: "S41",
    name: "Elevators",
    description:
      "A high-rise, cut open at the front, with its lifts and everybody who lives and works there. A tap picks a car, a floor or a person, and a tap on a floor calls a car or sends the chosen one. The button Controls opens a panel with seven tabs: the car, the lifts, the building, the day, events, views and a report. It lies over the lower part of the scene, and beside it on a wide screen. The first level is open, and the other seven are shifts with stars for short waits.",
    adjustments: [
      ["Time", "Up to 300 times as fast as real; above 2 times, the physics engine rests."],
      ["Stars", "For the average wait, waits over a minute and people who gave up."],
      ["Budget", "Better machines cost points in a shift; settings of the control are free."],
      ["Panel", "Covers 47% of the scene at most, and 392 points at the side."],
    ],
    keywords: "game lift simulator building crowd people dispatcher shaft counterweight day night rush panel controls sliders tabs 3d",
    clip: true,
  },
  {
    code: "S42",
    name: "Crash test",
    description:
      "An SUV, a sedan or a van, and four things to drive it into: a wall, a pole, an oncoming car and a parked one. The stick drives. Just before the car hits, time slows down and the eye goes to its side. Panels fold and tear, doors fly open, windows fall to crumbs, wheels bend and break away. A radiator that leaks lets the engine overheat, a bent wheel pulls to its side, and torn metal cuts tires. Repair starts over. Rapier, Box3D and Avian have it.",
    adjustments: [
      ["Strength", "Folds half a meter at 56 km/h into a wall, about as cars do in crash tests; weaker would look more dramatic."],
      ["Slow motion", "A tenth of real speed, until a sixth of a second after the last hard knock."],
      ["Eye", "Beside the car during a crash, behind it otherwise."],
    ],
    keywords: "car suv crash crumple damage deform wreck wall pole head-on soft body slow motion repair drive 3d",
    clip: true,
  },
  {
    code: "S43",
    name: "Punch",
    description:
      "A boxing glove on a spring arm, beside a parked car. A tap on the car aims, which a small ring shows, and the glove waits right in front of that spot, as high as the roof if need be. The white button punches. Jab, Hook and Haymaker are the strengths. Move puts the car elsewhere.",
    adjustments: [
      ["Strength", "A haymaker pushes the door in and the car aside; more would throw it."],
      ["Glove", "Two feet wide; a smaller one would leave deeper dents."],
    ],
    keywords: "crash car boxing glove fist hit dent door jab hook haymaker tap aim 3d",
    clip: true,
  },
  {
    code: "S44",
    name: "Wrecking ball on a car",
    description:
      "A heavy ball on a cable under a gantry, held back at one of three heights. A tap on the car aims it, and the white button lets it go. After a few swings the crane hauls it back. A finger can also take the ball, pull it back and let go. Nothing holds the car down: a high swing at the roof tips a van over.",
    adjustments: [
      ["Ball", "Heavy enough to go on through the car; a lighter one would bounce off."],
      ["Heights", "Low, half and high; the button could take any height."],
    ],
    keywords: "crash car swing cable gantry steel ball pull drag 3d",
    clip: true,
  },
  {
    code: "S45",
    name: "Hammer",
    description:
      "A giant hammer, raised over the spot tapped on the car: the roof, the hood or a door. The white button brings it down. Tap, Hit and Smash are the strengths.",
    adjustments: [
      ["Head", "As wide as a roof; a narrow one would punch holes."],
      ["Swing", "From above; it could swing from the side as well."],
    ],
    keywords: "crash car mallet sledge strike roof hood smash 3d",
    clip: true,
  },
  {
    code: "S46",
    name: "Cannon",
    description:
      "A cannon that points at the spot tapped on the car, and shoots an iron ball at one of three speeds once the white button is pressed. Balls stay on the ground, up to ten of them.",
    adjustments: [
      ["Ball", "Goes through both doors at the fastest; a larger one would push the car instead."],
      ["Speeds", "Weak, strong and full; a slider could set any."],
    ],
    keywords: "crash car shoot fire iron ball hole through 3d",
    clip: true,
  },
  {
    code: "S47",
    name: "Drop",
    description:
      "A magnet holds the car 3, 6 or 12 meters up, to land on its wheels, nose, side or roof, and lets go. Three levels put the ground, another car or posts under it. Move shifts and turns it up there, to land on another part. Lift takes the wreck up again.",
    adjustments: [
      ["Heights", "A drop from 12 meters hits at 55 km/h; higher would leave little of the car."],
      ["Under it", "Ground, car or posts; stairs or water could follow."],
    ],
    keywords: "crash car fall height crane magnet gantry nose roof lift 3d",
    clip: true,
  },
  {
    code: "S48",
    name: "Crusher",
    description:
      "A press as in a junkyard. It comes down on the car, presses it to the height of its wheels and goes up again. Stop holds it at any point. Move puts only a part of the car under it.",
    adjustments: [
      ["Speed", "About four seconds to the bottom; slower would show more."],
      ["Bottom", "Leaves the wheels and the floor; it could make a flat slab."],
    ],
    keywords: "crash car press junkyard flat hydraulic squash 3d",
    clip: true,
  },
  {
    code: "S49",
    name: "Road",
    description:
      "A street with houses and a crossing to drive along. Signs, mailboxes, bins, fences, lamp posts, a hydrant, traffic cones, barrels and a bagel stand break off or fly away, and the line at the top counts them. The eye stays behind the car. Time slows down for one hit every few seconds.",
    adjustments: [
      ["Things", "More than a hundred along 130 meters; more would slow a phone down."],
      ["Slow motion", "For a moment, and at the earliest three seconds after the last one; the button turns it off."],
      ["Hydrant", "Sprays for 14 seconds; it could go on."],
    ],
    keywords: "crash car street drive stop sign speed limit mailbox trash bin barrel drum cone fence lamp hydrant bagels stand bowl over 3d",
    clip: true,
  },
  {
    code: "S50",
    name: "Stunts",
    description:
      "Three places to drive wild: a ramp with two cars behind it, a deck 40 meters long that ends in the air, and a yard with walls, cars, crates and tires.",
    adjustments: [
      ["Ramp", "Clears one car at full throttle; steeper would clear both."],
      ["Yard", "No goal; it could count what broke."],
    ],
    keywords: "crash car jump ramp deck fall yard junkyard barrels crates tires 3d",
    clip: true,
  },
  {
    code: "S51",
    name: "Winch",
    description:
      "The car is clamped to the ground, and a winch on wheels hooks on to the spot tapped on it. Pull reels the cable in. 1 t, 5 t and 30 t are the strengths. Doors swing open and tear off their hinges, and the strongest pull takes the roof along. The line at the top shows how hard it pulls. Let go drops the cable.",
    adjustments: [
      ["Strengths", "A door withstands 1 tonne and not 5, and 30 pull the car apart; a slider could set any."],
      ["Cable", "Reels in at 0.9 meters a second; slower would show more."],
    ],
    keywords: "crash car cable rope hook tow pull tear apart door roof hinge clamp tonnes 3d",
    clip: true,
  },
  {
    code: "S52",
    name: "Stack",
    description:
      "A crane with a magnet puts up to five cars on top of each other between guide rails. Drop 20 t lowers a weight on them, and Lift 20 t takes it up again. The line at the top shows how much room is left in the lowest car.",
    adjustments: [
      ["Cars", "Five, all on the light damage model; more would need higher rails."],
      ["Weight", "Comes down at 11 km/h at most; falling freely, it would hit like a bomb."],
    ],
    keywords: "crash cars pile crane magnet weight flatten roof crush junkyard tower 3d",
    clip: true,
  },
  {
    code: "S53",
    name: "Pile-up",
    description:
      "A road with a container across it, two cars that came to a halt, and eight drivers of SUVs, sedans and vans who follow too closely. Go sends them off at 50, 80 or 120 km/h, and each one brakes a little too late. The line at the top counts the wrecks.",
    adjustments: [
      ["Cars", "Ten, all on the light damage model; it has room for twelve."],
      ["Drivers", "React after half a second to more than one; faster ones would stop in time."],
    ],
    keywords: "crash cars highway motorway chain collision traffic brake container barriers 3d",
    clip: true,
  },
  {
    code: "S54",
    name: "Grenade",
    description:
      "A hand grenade by the car. A tap chooses where it lies, also on the hood or the roof, and Under and Inside put it below the floor or among the seats. Pull the pin sets it off after a moment, in slow motion. Real does what a real one does: a short flash, gray smoke and dust, broken windows and doors full of holes. Movie adds a ball of fire that throws the car over and leaves it burning. The line at the top counts the holes.",
    adjustments: [
      ["Real", "As strong as 200 g of TNT, with 1,500 splinters at 1,900 m/s. The holes are drawn a little larger than they would be."],
      ["Movie", "The same blast, with a push of its own that takes the car a few meters up. It burns for 24 seconds."],
      ["Fuse", "1.4 seconds; a real one burns for about four."],
    ],
    keywords: "crash car bomb explosion explode blast shrapnel fragments fire flames smoke soot burn film 3d",
    clip: true,
  },
  {
    code: "S55",
    name: "Tumbler",
    description:
      "A side-view car perched above stairs, quarry ledges or a multi-tier parking ramp. Pick a compact, sedan, van or truck, its tilt and push force, then press Push! to send it tumbling down through crates, powder kegs and parked cars. The hood, roof, trunk and wheels tear off on hard impacts, and the eye tracks the wreck down to the bottom. Slow turns on slow motion.",
    adjustments: [
      ["Vehicles", "Four silhouettes with different masses and wheelbases; more shapes could join."],
      ["Tilts", "Flat, nose-first, roof-first or flipping; a drag could set any angle."],
      ["Stages", "Three drop-offs with kegs and parked cars at the bottom; steeper drops would throw wrecks further."],
    ],
    keywords: "game side scroller car stairs cliff quarry parking ramp tumble flip crash break apart parts kegs 3d",
    clip: true,
  },
  {
    code: "S56",
    name: "Scrap factory",
    description:
      "A side-view car shredder line with conveyors, hydraulic stomp presses, counter-rotating crush rollers, swinging steel pendulums and a scrap pit with explosive kegs. Run one car or a five-car wave at three belt speeds across three factory layouts, while hoods, cabins, trunks and wheels tear off on impact. Slow turns on slow motion.",
    adjustments: [
      ["Wave", "One car or five queued back to back; more cars would crowd the rollers."],
      ["Speed", "Normal, fast or overdrive speeds up the conveyors, presses, rollers and pendulums together."],
      ["Layouts", "Stomp line, pendulum gauntlet and a two-tier full shredder."],
    ],
    keywords: "game side scroller factory conveyor crusher press roller pendulum shredder scrap pit wave cars 3d",
    clip: true,
  },
  {
    code: "S57",
    name: "Ski jump",
    description:
      "A side-view alpine jump ramp with an adjustable kicker lip over a valley of distance markers, stacked junker cars, wooden barns and explosive kegs. Pick a vehicle, set the lip angle, toggle the roof rocket and drop in; Boost fires the remaining thruster fuel in mid-air, and Slow turns on slow motion.",
    adjustments: [
      ["Lip", "Low, medium or steep changes the launch angle off the end of the ramp."],
      ["Rocket", "Fires down the ramp and saves fuel for a mid-air boost."],
      ["Valleys", "Junker valley, Barn buster and Mega jump scale up the drop and targets."],
    ],
    keywords: "game side scroller ski jump ramp rocket boost distance barn junkers kegs flight landing 3d",
    clip: true,
  },
  {
    code: "S58",
    name: "Doom bridge",
    description:
      "A multi-span canyon bridge with a six-car convoy and demolition charges on every pier. In Sabotage mode, drop as many cars as possible into the river gorge with automatic or manual pier blasts; in Outrun mode, race ahead of a rolling collapse. Three layouts span a concrete viaduct, a double-deck trestle and a wide gorge. Slow turns on slow motion.",
    adjustments: [
      ["Modes", "Sabotage rewards cars dropped into the gorge; Outrun rewards cars that reach the far cliff."],
      ["Detonation", "Auto, Early or Manual timing, plus a Blow piers! button to trigger every remaining pier at once."],
      ["Bridges", "Canyon viaduct, double-deck Twin trestle and wide Gorge span."],
    ],
    keywords: "game side scroller bridge collapse demolition piers convoy canyon river sabotage outrun blast 3d",
    clip: true,
  },
  {
    code: "S59",
    name: "Car slingshot",
    description:
      "A giant side-view slingshot hurling a three-car salvo — a heavy van, a fast sedan and an explosive bomb car — into multi-story towers of girders, containers, fuel kegs and perched cars. Pull back anywhere to aim along the dotted arc and release to fire, or tap Launch. Three layouts scale from Container stack and Twin towers to Scrap fortress.",
    adjustments: [
      ["Salvo", "Van, sedan and hood-bomb compact in order; each breaks apart on impact and the bomb car detonates."],
      ["Aim", "Drag anywhere to tune launch angle and speed, with live trajectory dots."],
      ["Towers", "Container stack, Twin towers and four-story Scrap fortress."],
    ],
    keywords: "game side scroller slingshot catapult angry birds tower girders containers bomb car salvo aim trajectory 3d",
    clip: true,
  },
  {
    code: "S60",
    name: "Seesaw relay",
    description:
      "A side-view chain reaction of giant hinged seesaws, heavy drop weights, giant dominoes, explosive booster kegs and perched break-apart cars. Choose the drop weight mass, drop height and booster kegs, then release the anvil to fling each car onto the next catapult across Triple catapult, Domino relay and Canyon seesaws.",
    adjustments: [
      ["Weight", "5 t, 10 t or 20 t steel anvil changes how hard the first seesaw snaps."],
      ["Height", "Low, Mid or High sets the anvil's drop height."],
      ["Kegs", "Toggle explosive booster kegs on the seesaw catch pads for louder chain throws."],
    ],
    keywords: "game side scroller seesaw catapult relay rube goldberg chain reaction anvil dominoes kegs cars 3d",
    clip: true,
  },
  {
    code: "S61",
    name: "Crusher shaft",
    description:
      "A tall vertical scrap chute lined with angled baffles, steel Plinko pins, spinning paddles and explosive kegs. Drop four, six or eight cars into the shaft, trigger the 20 t overhead crusher block early or let it fall onto the heap, and fire Floor blast to throw the wreckage back through the pins.",
    adjustments: [
      ["Wave", "Four, six or eight cars in a mixed, compact or truck fleet."],
      ["Anvil", "Drops automatically once the cars pile up, or immediately with Drop 20 t."],
      ["Blast", "Two upward floor charges throw the pile back into the pins and overhead block."],
    ],
    keywords: "game side scroller crusher shaft plinko chute pins baffles anvil floor blast compact cars 3d",
    clip: true,
  },
  {
    code: "S62",
    name: "Scrapyard plow",
    description:
      "A bumpy downhill side-view scrapyard track packed with stacked junker cars, destructible wooden shacks, dirt kickers and fuel kegs. Bolt up to two upgrades onto the vehicle before launching, then fire the roof rocket or hood bomb as it plows through the yard.",
    adjustments: [
      ["Bolt-ons", "Pick up to two upgrades: steel wedge Plow, roof Rocket, Monster tires, or a nose-mounted Bomb."],
      ["Vehicle", "Cycles between Compact, Sedan, Van and Truck before launch."],
      ["Live triggers", "Boost! fires the roof rocket and Detonate! triggers the hood bomb mid-run."],
    ],
    keywords: "game side scroller scrapyard plow downhill junkers shacks bolt on upgrades wedge rocket monster bomb 3d",
    clip: true,
  },
  {
    code: "S63",
    name: "Cliff drop",
    description:
      "A realistic 2.5D side-view demolition cliff in the Crash tab. Launch a lighter-mesh crumpling SUV, sedan or van off a concrete overpass deck down quarry terraces, tilted steel shipping containers or a sky ramp into barrels, crates and parked cars below.",
    adjustments: [
      ["Launch", "Roll, Fast or Full send sets the speed off the top overpass deck."],
      ["Courses", "Stepped cliff, Container chute and Sky ramp."],
      ["Inspection", "Slow motion, timeline rewind, X-ray, Damage and Vehicle picker work as in every Crash scene."],
    ],
    keywords: "crash side view 2.5d cliff drop crumple realistic car quarry terraces container chute sky ramp 3d",
    clip: true,
  },
  {
    code: "S64",
    name: "Shredder line",
    description:
      "A realistic 2.5D side-view car shredder line in the Crash tab. Powered conveyor belts carry a crumpling SUV, sedan or van under staggered hydraulic stomp presses and swinging steel wrecking balls before dumping the wreck into a scrap pit.",
    adjustments: [
      ["Speed", "Normal, Fast or Overdrive speeds up the belts, hydraulic presses and pendulums together."],
      ["Layouts", "Stomp line, Pendulum gauntlet and Two-tier shredder."],
      ["Inspection", "Slow motion, timeline rewind, X-ray, Damage and Vehicle picker work as in every Crash scene."],
    ],
    keywords: "crash side view 2.5d shredder line factory conveyor stomp press pendulum wrecking ball crumple realistic car 3d",
    clip: true,
  },
  {
    code: "S65",
    name: "Alpine jump",
    description:
      "A realistic 2.5D side-view ski jump in the Crash tab. Drop a crumpling SUV, sedan or van down a high curved concrete ramp off an adjustable kicker lip with roof rocket boost, soaring over distance pylons, stacked containers and parked junker cars.",
    adjustments: [
      ["Lip", "Low, Mid or Steep tilts the launch ramp live before drop-in."],
      ["Rocket", "Fires down the in-run and reserves fuel for a mid-air Boost! push."],
      ["Valleys", "Junker valley, Container leap and Mega jump."],
    ],
    keywords: "crash side view 2.5d alpine ski jump ramp kicker lip rocket boost flight landing junkers containers crumple realistic car 3d",
    clip: true,
  },
  {
    code: "S66",
    name: "Bridge drop",
    description:
      "A realistic 2.5D side-view collapsing viaduct in the Crash tab. Send a three-car convoy of crumpling SUVs, sedans and vans across a multi-span concrete canyon bridge while demolition charges blow the piers in sequence or all at once.",
    adjustments: [
      ["Detonation", "Auto, Early or Manual timing, plus Blow piers! to drop every remaining span immediately."],
      ["Bridges", "Canyon viaduct, double-deck Twin trestle and Wide gorge."],
      ["Inspection", "Slow motion, timeline rewind, X-ray, Damage and Vehicle picker work as in every Crash scene."],
    ],
    keywords: "crash side view 2.5d bridge drop viaduct collapse demolition piers convoy canyon gorge crumple realistic car 3d",
    clip: true,
  },
  {
    code: "S67",
    name: "Car catapult",
    description:
      "A realistic 2.5D side-view car slingshot in the Crash tab. Aim the launch angle and tension to fling a crumpling SUV, sedan or van into multi-story container towers, crates, barrels and perched target cars.",
    adjustments: [
      ["Angle", "Low, Mid or High tilts the launch trajectory before firing."],
      ["Tension", "Cycles Soft, Hard or Full launch velocity."],
      ["Towers", "Container stack, Twin towers and Scrap fortress."],
    ],
    keywords: "crash side view 2.5d car catapult slingshot launch tower containers fortress perched cars crumple realistic 3d",
    clip: true,
  },
  {
    code: "S68",
    name: "Seesaw launch",
    description:
      "A realistic 2.5D side-view catapult seesaw chain reaction in the Crash tab. Drop a 20 t steel anvil onto a hinged seesaw to fling a crumpling SUV, sedan or van into relay catapults, towering concrete dominoes or a canyon container stack.",
    adjustments: [
      ["Height", "Low, Mid or High raises the hanging 20 t steel anvil before release."],
      ["Boost", "Cycles Normal, Strong or Max launch power off the catapult plank."],
      ["Courses", "Double catapult, Domino relay and Canyon seesaw."],
    ],
    keywords: "crash side view 2.5d seesaw launch catapult anvil relay dominoes chain reaction crumple realistic car 3d",
    clip: true,
  },
  {
    code: "S69",
    name: "Drop shaft",
    description:
      "A realistic 2.5D side-view vertical scrap chute in the Crash tab. Release a three-car wave of crumpling SUVs, sedans and vans through angled steel baffles, Plinko pins, spinning paddles or hydraulic jaws, drop a 20 t overhead crusher block onto the heap, and fire floor blasts to throw the wreckage back up the shaft.",
    adjustments: [
      ["Layouts", "Plinko chute, Paddle shaft and Crusher jaws."],
      ["Anvil", "Drop 20 t releases the overhead steel crusher block early or automatically after the wave."],
      ["Blast", "Two upward floor charges fling the cars in the pit back into the hazards."],
    ],
    keywords: "crash side view 2.5d drop shaft chute plinko pins paddles hydraulic jaws crusher anvil floor blast crumple realistic car 3d",
    clip: true,
  },
  {
    code: "S70",
    name: "Plow run",
    description:
      "A realistic 2.5D side-view downhill scrapyard ramming run in the Crash tab. Drive a crumpling SUV, sedan or van fitted with a front steel wedge plow, roof rocket boost and nose hood bomb through wooden shacks, crate barricades, barrels and parked junker cars.",
    adjustments: [
      ["Power", "Light, Heavy or Max sets the ramming speed and wedge plow push."],
      ["Rocket & Boom", "Arm the roof rocket for a launch burn plus mid-run Boost!, and tap Boom! to detonate the nose charge into the scrap pile."],
      ["Courses", "Junkyard run, Shack alley and Mega gauntlet."],
    ],
    keywords: "crash side view 2.5d plow run scrapyard ramming wedge rocket boost hood bomb shack junker cars crumple realistic 3d",
    clip: true,
  },
  {
    code: "G01",
    name: "Grab and throw",
    description:
      "With Grab, a body follows the finger and flies on when it lifts. In 3D it works the same way when the touch starts on a body.",
    adjustments: [
      ["Pull", "The body trails the finger; a stiffer pull would hold it right there."],
      ["Reach", "A near miss still takes hold; it could need an exact touch."],
    ],
    keywords: "drag move pick up toss fling",
    clip: true,
    note: short,
  },
  {
    code: "G02",
    name: "Pour",
    description:
      "With Spawn, a touch drops a new body, and dragging leaves a trail of them. In 3D each one is thrown into the scene.",
    adjustments: [
      ["Trail", "A body each short stretch of the drag; it could also keep pouring while the finger rests."],
      ["Shapes", "The same mix as in the pile; it could pour one chosen shape."],
    ],
    keywords: "spawn add create rain stream drag",
    clip: true,
    note: short,
  },
  {
    code: "G03",
    name: "Growing blast",
    description:
      "With Blast, a ring grows while the finger is down, for up to a second and a half. Lifting it throws everything inside outward.",
    adjustments: [
      ["Charging", "Holding longer makes it wider and stronger up to a limit; it could go off at once at a fixed size."],
      ["Direction", "It throws outward; it could also pull inward."],
    ],
    keywords: "explosion bomb charge hold shockwave",
    clip: true,
    note: short,
  },
  {
    code: "G04",
    name: "Orbit",
    description: "With Grab, a drag that starts on empty space in 3D circles the camera around the scene.",
    adjustments: [
      ["Center", "Always around the middle of the scene; two fingers could move that point."],
      ["Coasting", "It stops with the finger; it could turn on for a moment."],
    ],
    keywords: "camera rotate turn view 3d circle",
    clip: true,
    note: short,
  },
  {
    code: "G05",
    name: "Rip",
    description:
      "Cloth pulled hard with Grab tears where it stretches most, and the finger keeps the piece it holds. Blasts and thrown bodies tear it as well.",
    adjustments: [
      ["Strength", "A firm pull rips it; a tougher sheet would need a throw or a blast."],
      ["Scraps", "Very small pieces stay attached; they could come off too."],
    ],
    keywords: "tear cloth sheet shred hole",
    clip: true,
    note: short,
  },
  {
    code: "G06",
    name: "Snap",
    description:
      "A chain pulled or blasted hard enough breaks at one link and the rest falls. The wrecking ball comes off its cable the same way.",
    adjustments: [
      ["Strength", "A firm pull breaks it; a weaker chain would snap under its own swing."],
      ["Break", "One link gives, wherever the pull is greatest; it could shatter whole."],
    ],
    keywords: "tear break rope chain cable link",
    clip: true,
    note: short,
  },
  {
    code: "G07",
    name: "Stick",
    description:
      "A round pad at the lower left of Car, Walker, RC race, Road, Crash test, Stunts, Space and Flight. In a car, up is the throttle wherever the car faces, down brakes and then reverses, and left and right steer. The throttle is all the way open before the knob reaches the rim, which leaves room to steer, and a small push to a side turns a little. The walker goes the way the knob points on the screen, and so does the ship in Space. In Flight it climbs, dives and turns. Letting go stops the cars and the walker, and the ships drift. In Space and Flight a finger elsewhere on the scene brings the pad along.",
    adjustments: [
      ["Side", "At the lower left, with the buttons at the right; it could swap sides."],
      ["Size", "Two fifths of the scene's shorter side, between 144 and 192 points across; a smaller one would hide less of the scene and steer less finely."],
    ],
    keywords: "joystick thumb drive steer walk pad control knob",
  },
  {
    code: "G08",
    name: "Going up close",
    description:
      "In Crash, a tap on the car brings the eye up to that spot, to look at a dent or a crack, and a tap beside the car takes it back. Where a tap aims a machine, it does this while the bar looks back in time. Two fingers or the mouse wheel zoom, and one finger turns the eye.",
    adjustments: [
      ["Distance", "About two meters away; closer would show single triangles."],
      ["Return", "A tap beside the car; it could also return by itself with the next hit."],
    ],
    keywords: "inspect look closer zoom pinch dent damage detail tap",
  },
  {
    code: "G09",
    name: "Moving the car",
    description:
      "In Punch, Wrecking ball, Hammer, Cannon, Drop, Crusher, Winch and Grenade, the Move button puts a yellow ring around the car. A finger on the car drags it along the ground, and a finger on the ring turns it. A tap still aims. Repair mends the car where it stands.",
    adjustments: [
      ["Ring", "Around the whole car, on the ground; under a magnet it hangs with the car and a drag to a side turns it."],
      ["Reach", "Within a few meters of the middle; farther would need a camera that travels."],
    ],
    keywords: "crash car reposition place turn rotate drag ring slide spin part side",
    clip: true,
  },
  {
    code: "M01",
    name: "Pull line",
    description: "The white line from a held body to a dot under the finger. It shows how far the body lags behind.",
    adjustments: [["Line", "Straight and even; it could thicken with the pull."]],
    keywords: "grab rubber band string tether finger drag",
    note: short,
  },
  {
    code: "M02",
    name: "Blast ring",
    description: "The orange circle around a blast that is being held. Everything inside it will be thrown.",
    adjustments: [
      ["Edge", "A hard outline with a faint fill; it could fade outward as the force does."],
      ["Limit", "It stops growing silently at its largest; it could pulse there."],
    ],
    keywords: "explosion radius circle reach charge",
    note: short,
  },
  {
    code: "M03",
    name: "Blast flash",
    description: "The ring again as the blast goes off: it starts small, spreads to its full reach and fades within a third of a second.",
    adjustments: [["Duration", "A brief flash; a longer one would be easier to follow."]],
    keywords: "explosion shockwave fade wave",
    note: short,
  },
  {
    code: "M04",
    name: "Speed colors",
    description: "Bodies colored by how fast they move, from dark blue at rest to red at 12 meters a second.",
    adjustments: [
      ["Key", "No legend on the screen; a small scale could say what red means."],
      ["Steps", "Eight separate colors; a smooth ramp would hide the jumps."],
    ],
    keywords: "heat map velocity color by speed",
    note: short,
  },
  {
    code: "M05",
    name: "Sleep colors",
    description: "Bodies colored by whether the engine still works on them: orange while awake, gray once asleep.",
    adjustments: [["Contrast", "Orange awake and gray asleep; bodies about to sleep could have a shade between."]],
    keywords: "resting awake asleep idle color by sleep",
    note: short,
  },
  {
    code: "M06",
    name: "Contact points",
    description: "Small red dots where bodies touch each other, the walls or the floor.",
    adjustments: [["Size", "All alike; it could grow with the force of the contact."]],
    keywords: "collision touch dots debug",
    note: short,
  },
  {
    code: "M07",
    name: "Velocity lines",
    description: "White lines from the middle of each moving body toward where it is heading. Longer is faster.",
    adjustments: [
      ["Ends", "Plain lines; arrowheads would show which end leads."],
      ["Length", "Grows with speed; a fixed length would show direction only."],
    ],
    keywords: "arrows vectors speed direction debug",
    note: short,
  },
  {
    code: "M08",
    name: "Bounding boxes",
    description: "Thin green boxes around the bodies, turned with them.",
    adjustments: [["Turning", "Each box turns with its body; an upright box would show what the engine compares first."]],
    keywords: "bounds outline frame box wireframe debug",
    note: short,
  },
  {
    code: "M09",
    name: "Finder arrows",
    description:
      "In Flight, a thin ring around what matters most, or an arrow at the edge of the screen that shows which way to turn for it. Orange is the nearest rock, yellow the nearest loose gold, pink the saucer, and green the planet that pays for the gold on board.",
    adjustments: [
      ["Number", "One of each kind; showing all rocks would crowd the edge."],
      ["Distance", "Not shown; the arrow could shrink with it."],
    ],
    keywords: "indicator pointer offscreen marker target ring compass radar direction",
  },
  {
    code: "M10",
    name: "Damage colors",
    description:
      "With Damage in Crash, the panels turn from gray through blue, green and yellow to red by how far they have bent.",
    adjustments: [
      ["Scale", "Red begins at a fold that no body shop would straighten; a finer scale would show small dents."],
    ],
    keywords: "stress deform bend heat map color panels damage",
  },
  {
    code: "M11",
    name: "X-ray",
    description:
      "In Crash, the panels vanish and the beams that hold the car together show: in cool colors while they are whole, and from orange to red where they gave.",
    adjustments: [
      ["Beams", "All of them, as thin lines; only the strong ones would be easier to read."],
      ["Damage", "One of the two views at a time."],
    ],
    keywords: "structure frame beams see through wireframe damage",
  },
  {
    code: "M12",
    name: "Open panels",
    description:
      "In Crash, doors, the hood and the hatch or trunk lid come off their latches when they are hit or pulled hard enough. They swing on their hinges as the car moves, up to a strap, and tear off if that is not the end of it. Wind lifts an open hood.",
    adjustments: [
      ["Latch", "Holds about as much as standards ask of a real one; a weaker one would open doors in every bump."],
      ["Strap", "Lets a door open by 65 to 75 degrees."],
    ],
    keywords: "door hood bonnet hatch trunk swing flap hinge latch loose hang tear off",
  },
  {
    code: "P01",
    name: "Game figures",
    description:
      "The line over a game or toy: the level's name at the left, and what counts at the right, with the best result so far once there is one. The nerd stats take its place while they are open.",
    adjustments: [
      ["Background", "None; a dark one would help over a bright scene."],
      ["Best", "Shown for the current level only; a list could show all levels."],
    ],
    keywords: "score hud pawns shots par strokes points lives best record level name",
  },
  {
    code: "P02",
    name: "Game hint",
    description:
      "A dark strip near the bottom of a game or toy, or under the top line where buttons take the bottom, that says how to play, until the first shot, or what just happened, such as a splash.",
    adjustments: [["Stays", "Until the first shot; it could fade after a few seconds."]],
    keywords: "help instruction message toast how to play tip",
  },
  {
    code: "P03",
    name: "End card",
    description:
      "What appears when a level is won or lost: how it went, up to three stars, whether it was the best yet, and buttons to play again or go on. Results count as a record only while gravity, sideways pull, bounce, friction and time scale are at their defaults.",
    adjustments: [
      ["Place", "At the bottom, so that the scene stays in view; it could sit in the middle."],
      ["Stars", "Appear at once; they could come one by one."],
    ],
    keywords: "result win lose stars score next level play again record best game over dialog",
  },
  {
    code: "P04",
    name: "Level picker",
    description: "Arrows around the number of the level, in place of the tools. Every level is open from the start.",
    adjustments: [["Choice", "One level at a time; a list could show all of them with their stars."]],
    keywords: "level hole previous next arrows select",
  },
  {
    code: "P05",
    name: "Aim dots",
    description:
      "Dots that show where a shot will go while the finger is down. In Siege they follow the first part of the ball's path, and in Golf a longer row means a harder stroke. In Flight they always show, ahead of the nose.",
    adjustments: [
      ["Length", "Shows only the first part of the path; all of it would make aiming easy."],
      ["Finger", "Pulling away from the target aims, as with a slingshot; pushing toward it could aim instead."],
    ],
    keywords: "trajectory preview path dotted line aim power direction",
  },
  {
    code: "P06",
    name: "Game buttons",
    description:
      "Rows of buttons at the lower left of a game that needs more than a finger on the scene, or at the lower right beside a stick. The chosen one is blue, the one to press next is white, and one that would do nothing now is faint. They leave once the end card shows.",
    adjustments: [
      ["Place", "At the bottom, near the thumb; they cover the lower part of the scene."],
      ["Labels", "Words; icons would take less room and need learning."],
    ],
    keywords: "game controls keys tools materials undo clear test edit run palette tray deck",
  },
  {
    code: "P07",
    name: "Damage report",
    description:
      "The panel behind the button Car in Crash. Mechanics lists the engine, its temperature, the radiator, the steering and the wheels. Body lists the bumpers, doors, hood, hatch or trunk lid, roof and cabin. The worse a part is, the redder its state. Going back in time shows the car as it was then. Its third tab is Vehicle (P08).",
    adjustments: [
      ["Height", "About half of the scene, with the car above it; on a wide screen it is beside the car."],
      ["Order", "Always the same; the worst parts could come first."],
    ],
    keywords: "status list engine coolant radiator leak temperature steering doors panel tabs",
  },
  {
    code: "P08",
    name: "Vehicle tab",
    description:
      "The third tab of the panel behind the button Car in Crash. Vehicle picks an SUV, a sedan or a van, which differ in size, mass, engine, driven wheels and doors. How cars crumple picks the full car or the light one, which only dents and suits a slow phone. Either starts over with a whole car, and the next scene keeps both.",
    adjustments: [
      ["Place", "Two taps away; a picker over the scene would be one, and would cover more of it."],
      ["Choices", "Three vehicles in one row; more would need a second one."],
    ],
    keywords: "choose car type suv sedan van full light model slow phone selector",
  },
  {
    code: "R01",
    name: "Record button",
    description:
      "The button over the lower left of the scene that starts a recording, or over the lower right where a stick takes the left. Only Box3D can record, so it shows for that engine alone, in every scene.",
    adjustments: [
      ["Place", "Over the lower left of the scene; it could join the toolbar."],
      ["Label", "One word; a red dot could go with it."],
    ],
    keywords: "record capture tape replay box3d",
  },
  {
    code: "R02",
    name: "Recording state",
    description:
      "A red dot and the seconds recorded so far, in place of the record button. Stop and watch ends the recording and plays it. After a minute that happens by itself.",
    adjustments: [
      ["Limit", "One minute; a longer one would take more memory."],
      ["Emphasis", "A steady dot; a blinking one would be harder to miss."],
    ],
    keywords: "recording seconds timer watch the replay stop red",
  },
  {
    code: "R03",
    name: "Replay bar",
    description:
      "The bar shows the time and lets you drag to any moment in a looping recording. In Car, the camera stays with the truck when you skip ahead or the recording starts over. End replay returns to the scene where it was left.",
    adjustments: [
      ["Touch", "The scene only turns during a replay; bodies cannot be moved."],
      ["Speed", "Plays at the speed it was recorded; it could offer slow motion."],
    ],
    keywords: "playback scrub seek timeline slider end replay loop",
  },
  {
    code: "R04",
    name: "Rewind bar",
    description:
      "The bar under the buttons in Crash. It keeps the last 45 seconds. Dragging goes to any moment, back and forth, and the scene waits meanwhile. Yellow marks show where something hit hard. The button at its left replays the last hit, then holds and plays on. Live returns to now, and so does any button that does something to the car. Its dot is red while the scene is live, and it has an outline while there is a way back.",
    adjustments: [
      ["Length", "45 seconds; more would take more memory."],
      ["Speed", "Plays as fast as it was seen, slow motion included; a slower one could be offered."],
    ],
    keywords: "scrubber timeline rewind replay back forward time seek collision marks live pause",
    clip: true,
  },
  {
    code: "N01",
    name: "Stats panel",
    description:
      "The see-through panel over the top left of the scene, with a graph and rows of figures. The cpu and gpu rows say how much of the phone's whole processor and graphics chip the app uses, where 100% is flat out. The figures refresh once a second.",
    adjustments: [
      ["Place", "Over the top left; it could sit at the bottom or be dragged."],
      ["Rows", "Every figure at once; only the first few could show until it is tapped."],
      ["Backing", "Dark and see-through; a solid one would read better over busy scenes."],
    ],
    keywords: "nerd stats fps cpu gpu processor load percent overlay hud performance figures debug",
  },
  {
    code: "N02",
    name: "Frame graph",
    description:
      "The bars at the top of the stats panel, one for each second. The solid part is the typical frame and the faint part above it the slowest. Each is green, yellow or red by how long that frame took.",
    adjustments: [
      ["Pace", "One bar a second; a bar for every frame would show each hitch but flicker."],
      ["Fill", "Grows from the left until it is full, then moves on; it could start at the right."],
    ],
    keywords: "frame time chart bars histogram fps",
  },
  {
    code: "N03",
    name: "Frame budget line",
    description:
      "The pale line across the middle of the frame graph. Bars that stay at or below it keep up with 60 frames a second.",
    adjustments: [["Target", "60 frames a second; it could follow the screen's own rate."]],
    keywords: "60 fps threshold target 16.7 ms limit",
  },
  {
    code: "N04",
    name: "Render rows",
    description:
      "Three more rows at the end of the stats panel in 3D: the graphics chip, the size 3D renders at with its antialiasing, and how each frame reaches the screen.",
    adjustments: [["Place", "At the end of the panel; they could follow the draw times they explain."]],
    keywords: "gpu chip target resolution msaa route readback shared texture 3d",
  },
  {
    code: "N05",
    name: "Short stats",
    description: "The stats panel while the tweak panel is open. It keeps the graph and the first eight rows, so the scene stays visible.",
    adjustments: [["Rows", "The graph and the first eight rows; the graph alone would free more of the scene."]],
    keywords: "compact collapsed small nerd stats",
  },
  {
    code: "T01",
    name: "Tweak panel",
    description:
      "The panel that opens between the scene and the toolbar. It scrolls through the World, Solver and Picture sections, and 3D rendering in a 3D scene.",
    adjustments: [
      ["Height", "Less than half of the screen; it could be dragged taller."],
      ["Sections", "All in one long scroll; they could fold or become tabs."],
    ],
    keywords: "settings sheet drawer options parameters world solver",
  },
  {
    code: "T02",
    name: "Slider row",
    description: "A name, a slider and its current value. Most changes reach the running scene at once.",
    adjustments: [
      ["Value", "Shown after the slider and only to read; tapping it could take an exact number."],
      ["Defaults", "Nothing marks them; a tick on the track could."],
    ],
    keywords: "gravity bodies bounce friction time scale knob value number",
  },
  {
    code: "T03",
    name: "Switch row",
    description: "A tweak that is on or off. The whole row takes the tap.",
    adjustments: [["Side", "The switch stands before its name; it could line up at the right edge with the values."]],
    keywords: "toggle checkbox contact points velocities bounding boxes shadows sleep ropes cloth tear",
  },
  {
    code: "T04",
    name: "Choice row",
    description: "A tweak with a few named values side by side, such as Color by and Antialiasing.",
    adjustments: [["Width", "The choices stand together at the left; they could spread over the whole row."]],
    keywords: "segmented color by palette speed sleep options",
  },
  {
    code: "T05",
    name: "3D rendering section",
    description:
      "Zoom, resolution, antialiasing and shadows, at the end of the tweak panel in 3D scenes only. The Android app adds a Frame route row here.",
    adjustments: [["Position", "Last in the panel; in 3D it could come first."]],
    keywords: "zoom resolution antialiasing msaa shadows frame route quality graphics",
    note: "Desktop version",
  },
  {
    code: "T06",
    name: "Restore defaults",
    description: "The outlined button after the last section. It returns every tweak to its default and restarts the scene.",
    adjustments: [
      ["Scope", "Every tweak at once; each section could have its own."],
      ["Safety", "Acts at once; it could offer to undo."],
    ],
    keywords: "reset settings button undo",
  },
  {
    code: "T07",
    name: "Version line",
    description:
      "The version in use at the very end of the tweak panel, with what the last check for updates found below it. Only the Android app has the button.",
    adjustments: [["Place", "At the very end of the tweaks; it could sit in a menu of its own."]],
    keywords: "about check for updates up to date version number",
  },
  {
    code: "U01",
    name: "Update card",
    description:
      "The card over the lower edge of the scene when a new version is out. It shows the release notes and offers Update or Not now. Android only.",
    adjustments: [
      ["Place", "Over the lower edge of the scene; it could be a line in the header until it is tapped."],
      ["Notes", "Shown in full and scrolling when long; they could fold behind a link."],
    ],
    keywords: "new version available banner popup release notes changelog",
  },
  {
    code: "U02",
    name: "Permission request",
    description: "The update card when Android must first allow this app to install updates. It leads to the system's settings.",
    adjustments: [["Timing", "Asks after Update is chosen; it could ask when the app first opens."]],
    keywords: "allow from this source settings install unknown apps",
  },
  {
    code: "U03",
    name: "Download progress",
    description: "The update card while the new version arrives, with a bar, the megabytes so far and a Cancel button.",
    adjustments: [
      ["Figures", "Megabytes so far; it could give the time left."],
      ["Size", "The whole card; it could shrink to a bar while the scene is in use."],
    ],
    keywords: "downloading progress bar megabytes cancel",
  },
  {
    code: "U04",
    name: "Installing notice",
    description: "The update card while Android replaces the app. It has no buttons, because this step cannot be stopped.",
    adjustments: [["Progress", "Text only; a moving bar could show that it is busy."]],
    keywords: "installing closes reopen",
  },
  {
    code: "U05",
    name: "Confirm request",
    description: "The update card while Android asks whether to install. Ask again brings the system's question back.",
    adjustments: [["Repeat", "The system's question returns only when asked; it could return on its own when the app opens."]],
    keywords: "confirm ask again system dialog",
  },
  {
    code: "U06",
    name: "Update failure",
    description: "The update card when an update stopped. It gives the reason and offers to try again.",
    adjustments: [
      ["Emphasis", "Looks like every other card; a warning color or icon could set it apart."],
      ["Retry", "Waits for a tap; it could try again once the connection is back."],
    ],
    keywords: "error not updated failed retry try again connection",
  },
];
