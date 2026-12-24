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
      "The two rows above the scene. The first picks 2D or 3D and the engine, the second picks the scene. On a phone it starts below the status bar.",
    adjustments: [
      ["Spacing", "The gap between the rows and around them, and so how much height is left for the scene."],
      ["Order", "Which choice sits in which row."],
    ],
    keywords: "top bar navigation menu",
  },
  {
    code: "B02",
    name: "Dimension switch",
    description:
      "2D and 3D side by side at the top left. Switching returns to the engine and scene last used in that dimension.",
    adjustments: [
      ["Labels", "The words on the two choices."],
      ["Remembered scene", "What each side opens on before it has been used."],
    ],
    keywords: "2d 3d space toggle mode flat solid",
  },
  {
    code: "B03",
    name: "Engine picker",
    description:
      "The physics engines for the current dimension: Rapier and Box2D in 2D; Rapier, Box3D and Avian in 3D. Switching starts the same scene on the chosen engine.",
    adjustments: [
      ["Width", "Whether it fills the rest of the row or only fits its labels."],
      ["Order", "Which engine comes first."],
    ],
    keywords: "rapier box2d box3d avian physics backend",
  },
  {
    code: "B04",
    name: "Scene picker",
    description:
      "The row of scenes that the current engine can run. It scrolls sideways when the names need more room than the screen has.",
    adjustments: [
      ["Segment padding", "The space beside each name, and so how many fit without scrolling."],
      ["Order", "Which scene comes first."],
    ],
    keywords: "tabs strip pile pyramid galton chains ragdolls jelly demo list",
  },
  {
    code: "B05",
    name: "Selected segment",
    description:
      "The lighter plate and bold text that mark the current choice in every strip of choices: dimension, engine, scene, tool and some tweaks.",
    adjustments: [
      ["Plate color", "How strongly the choice stands out from the dark strip."],
      ["Text weight", "How bold the chosen name is next to the others."],
      ["Corner radius", "How round the plate is inside its strip."],
    ],
    keywords: "active tab highlight pill segmented control chosen",
  },
  {
    code: "B06",
    name: "Toolbar",
    description:
      "The row below the scene, with the tool picker on the left and five icon buttons on the right. On a phone it ends above the navigation bar.",
    adjustments: [
      ["Button size", "How large a target each icon is, 40 points now."],
      ["Spacing", "The gap between the buttons and around the row."],
    ],
    keywords: "bottom bar footer controls dock",
  },
  {
    code: "B07",
    name: "Tool picker",
    description:
      "Grab, Spawn and Blast at the bottom left. It decides what a touch on the scene does.",
    adjustments: [
      ["Labels", "The names of the tools, or icons in their place."],
      ["First tool", "Which one is chosen when the app opens."],
    ],
    keywords: "grab spawn blast mode finger touch action",
  },
  {
    code: "B08",
    name: "Playback buttons",
    description:
      "Pause, step once and reset. Stepping pauses the scene and moves it by one physics step; reset builds it again from the start.",
    adjustments: [
      ["Icons", "The picture on each button."],
      ["Step size", "How many physics steps one press runs."],
    ],
    keywords: "pause play stop restart transport step reset",
  },
  {
    code: "B09",
    name: "Paused state",
    description:
      "While the scene stands still, the pause button turns into a run button. Nothing else on the screen says so.",
    adjustments: [
      ["Emphasis", "How clearly the screen shows that the scene is paused."],
      ["Icon", "What the button shows in place of the pause sign."],
    ],
    keywords: "run play frozen stopped resume",
  },
  {
    code: "B10",
    name: "Panel buttons",
    description:
      "The last two buttons of the toolbar open the nerd stats and the tweak panel. Each has a lighter plate while its panel is open.",
    adjustments: [
      ["Lit color", "How strongly an open panel's button stands out."],
      ["Icons", "The pulse and the sliders."],
    ],
    keywords: "stats tweaks toggle settings activity sliders on lit",
  },
  {
    code: "B11",
    name: "Button tooltip",
    description:
      "The name of an icon button, shown when a mouse rests on it. Touch screens never show it.",
    adjustments: [
      ["Wording", "The name each button gives."],
      ["Delay", "How long the mouse rests before it appears."],
    ],
    keywords: "hint hover label help",
  },
  {
    code: "S01",
    name: "Flat scene",
    description:
      "A 2D scene as it fills the screen between the bars. The arena is always 10 meters wide and as tall as the screen allows.",
    adjustments: [
      ["Palette", "The six colors that bodies take in turn."],
      ["Backdrop", "The dark blue behind everything."],
      ["Arena width", "How many meters fit across, and so how large bodies look."],
    ],
    keywords: "2d pile view canvas stage arena area bodies",
  },
  {
    code: "S02",
    name: "Solid scene",
    description:
      "A 3D scene as it fills the screen between the bars, with a gray platform, one light and shadows. The platform sits in the lower half, clear of the stats.",
    adjustments: [
      ["Camera angle", "Where the view starts and how far away it is."],
      ["Light", "The direction and strength of the light and the shadows."],
      ["Platform", "The size and color of the ground."],
    ],
    keywords: "3d view canvas stage bevy platform ground floor camera",
  },
  {
    code: "S03",
    name: "Spoke",
    description: "The dark line from the middle of a 2D ball to its edge. It shows how the ball turns.",
    adjustments: [
      ["Strength", "How dark the line is on the ball."],
      ["Length", "How far it reaches from the middle."],
    ],
    keywords: "ball circle radius line rotation spin",
  },
  {
    code: "S04",
    name: "Pyramid",
    description: "A wall of 2D bricks that narrows to one at the top, each row in one of six colors.",
    adjustments: [
      ["Brick size", "How wide and tall each brick is."],
      ["Rows", "How high it stands at a given body count, 17 rows at most."],
    ],
    keywords: "bricks stack triangle 2d",
    note: short,
  },
  {
    code: "S05",
    name: "Galton board",
    description: "Balls fall through rows of fixed pegs and gather in the bins below.",
    adjustments: [
      ["Peg spacing", "How far apart the pegs are, and so how the balls spread."],
      ["Bins", "How many there are and how tall their walls stand."],
    ],
    keywords: "galton pegs bins pachinko plinko bean machine 2d",
  },
  {
    code: "S06",
    name: "Chains",
    description: "Ropes of linked capsules with a weight at the end. They start strung out sideways and swing down.",
    adjustments: [
      ["Links", "How many each rope has and how thick they are."],
      ["Weight", "The size of the ball at the end."],
    ],
    keywords: "rope pendulum links swing 2d",
    note: short,
  },
  {
    code: "S07",
    name: "Ragdolls",
    description: "Jointed figures, each in one color, that drop and fold on the floor.",
    adjustments: [
      ["Proportions", "The size of the head, body and limbs."],
      ["Joint limits", "How far the neck, arms and legs bend."],
    ],
    keywords: "people figures dolls limbs joints 2d",
    note: short,
  },
  {
    code: "S08",
    name: "Jelly",
    description: "Soft round bodies that squash under each other, with a few rigid ones among them. Only Rapier has it.",
    adjustments: [
      ["Softness", "How far a blob gives way."],
      ["Blob size", "How large the soft bodies are next to the rigid ones."],
    ],
    keywords: "soft body blob squishy slime 2d",
    note: short,
  },
  {
    code: "S09",
    name: "3D pile",
    description: "Balls, boxes and capsules that pour onto the platform. The scene picker calls it Pile.",
    adjustments: [
      ["Body size", "The four sizes that bodies come in."],
      ["Column", "How wide the falling column is before it spreads."],
    ],
    keywords: "heap pile balls boxes capsules",
    note: short,
  },
  {
    code: "S10",
    name: "Wrecking ball",
    description: "A heavy yellow ball on a cable swings through a brick wall.",
    adjustments: [
      ["Ball", "Its size and weight."],
      ["Swing", "How far back it starts and how long the cable is."],
      ["Wall", "The size of the bricks and how many stand in a row."],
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
      ["Tile spacing", "The gap between tiles, and so how fast the wave runs."],
      ["Color bands", "How many tiles in a row share a color."],
    ],
    keywords: "domino spiral tiles chain reaction 3d",
    note: short,
  },
  {
    code: "S12",
    name: "Rope bridge",
    description: "Planks strung between two towers, with bodies falling onto them. The scene picker calls it Bridge.",
    adjustments: [
      ["Planks", "How many there are and how wide."],
      ["Load", "How many bodies fall on the bridge."],
    ],
    keywords: "bridge planks towers suspension 3d",
    note: short,
  },
  {
    code: "S13",
    name: "Starting notice",
    description:
      "“Starting Bevy…” in the middle of an empty scene, the first time 3D opens. The same place says so when the device cannot render 3D.",
    adjustments: [
      ["Wording", "What it says while 3D loads."],
      ["Style", "The size and color of the text, or a progress sign beside it."],
    ],
    keywords: "loading bevy splash wait error no gpu",
  },
  {
    code: "S14",
    name: "Cloth",
    description:
      "A red sheet that hangs from a frame, with bodies on both sides to throw at it. Only Rapier has it.",
    adjustments: [
      ["Fabric", "How stiff it is and how far it stretches before it rips."],
      ["Size", "How wide and long the sheet is."],
      ["Color", "The color of the sheet, or a pattern on it."],
    ],
    keywords: "sheet curtain fabric flag soft body 3d",
    note: short,
  },
  {
    code: "G01",
    name: "Grab and throw",
    description:
      "With Grab, a body follows the finger and flies on when it lifts. In 3D it works the same way when the touch starts on a body.",
    adjustments: [
      ["Pull", "How fast the body catches up with the finger."],
      ["Reach", "How near to a body a touch still takes hold of it."],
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
      ["Rate", "How far the finger moves between two bodies."],
      ["Size", "How large the new bodies are."],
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
      ["Growth", "How fast the ring grows and how large it gets."],
      ["Force", "How hard the bodies are thrown."],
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
      ["Speed", "How far the camera turns for a given drag."],
      ["Tilt limits", "How low and how high the camera can go."],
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
      ["Strength", "How hard a pull it takes."],
      ["Scraps", "The smallest piece that comes off."],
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
      ["Strength", "How hard a pull it takes."],
      ["Break", "Where along the chain it gives."],
    ],
    keywords: "tear break rope chain cable link",
    clip: true,
    note: short,
  },
  {
    code: "M01",
    name: "Pull line",
    description: "The white line from a held body to a dot under the finger. It shows how far the body lags behind.",
    adjustments: [
      ["Thickness", "How wide the line is."],
      ["Dot size", "How large the end under the finger is."],
    ],
    keywords: "grab rubber band string tether finger drag",
    note: short,
  },
  {
    code: "M02",
    name: "Blast ring",
    description: "The orange circle around a blast that is being held. Everything inside it will be thrown.",
    adjustments: [
      ["Color", "The orange of the edge and the fainter fill."],
      ["Edge", "How thick the outline is."],
    ],
    keywords: "explosion radius circle reach charge",
    note: short,
  },
  {
    code: "M03",
    name: "Blast flash",
    description: "The ring again as the blast goes off: it starts small, spreads to its full reach and fades within a third of a second.",
    adjustments: [
      ["Duration", "How long it stays visible."],
      ["Brightness", "How strong it is before it fades."],
    ],
    keywords: "explosion shockwave fade wave",
    note: short,
  },
  {
    code: "M04",
    name: "Speed colors",
    description: "Bodies colored by how fast they move, from dark blue at rest to red at 12 meters a second.",
    adjustments: [
      ["Color ramp", "The eight colors from slow to fast."],
      ["Top speed", "The speed that reads as red."],
    ],
    keywords: "heat map velocity color by speed",
    note: short,
  },
  {
    code: "M05",
    name: "Sleep colors",
    description: "Bodies colored by whether the engine still works on them: orange while awake, gray once asleep.",
    adjustments: [["Colors", "The orange and the gray, and how far apart they look."]],
    keywords: "resting awake asleep idle color by sleep",
    note: short,
  },
  {
    code: "M06",
    name: "Contact points",
    description: "Small red dots where bodies touch each other, the walls or the floor.",
    adjustments: [
      ["Size", "How large each dot is."],
      ["Color", "How well the dots stand out from the bodies."],
    ],
    keywords: "collision touch dots debug",
    note: short,
  },
  {
    code: "M07",
    name: "Velocity lines",
    description: "White lines from the middle of each moving body toward where it is heading. Longer is faster.",
    adjustments: [
      ["Length", "How long a line is for a given speed."],
      ["Thickness", "How wide the lines are."],
    ],
    keywords: "arrows vectors speed direction debug",
    note: short,
  },
  {
    code: "M08",
    name: "Bounding boxes",
    description: "Thin green boxes around the bodies, turned with them.",
    adjustments: [
      ["Color", "The green and how transparent it is."],
      ["Thickness", "How wide the outlines are."],
    ],
    keywords: "bounds outline frame box wireframe debug",
    note: short,
  },
  {
    code: "N01",
    name: "Stats panel",
    description:
      "The see-through panel over the top left of the scene, with a graph and rows of figures. The figures refresh once a second.",
    adjustments: [
      ["Width", "How much of the scene it covers."],
      ["Opacity", "How much of the scene shows through."],
      ["Rows", "Which figures it lists and in what order."],
    ],
    keywords: "nerd stats fps overlay hud performance figures debug",
  },
  {
    code: "N02",
    name: "Frame graph",
    description:
      "The bars at the top of the stats panel, one for each second. The solid part is the typical frame and the faint part above it the slowest. Each is green, yellow or red by how long that frame took.",
    adjustments: [
      ["Height", "How tall the graph is, and so how well small changes show."],
      ["Colors", "The green, yellow and red, and the frame times where they change."],
      ["Span", "How many bars it keeps, 60 now."],
    ],
    keywords: "frame time chart bars histogram fps",
  },
  {
    code: "N03",
    name: "Frame budget line",
    description:
      "The pale line across the middle of the frame graph. Bars that stay at or below it keep up with 60 frames a second.",
    adjustments: [
      ["Strength", "How clearly it shows over the bars."],
      ["Target", "The frame rate it stands for."],
    ],
    keywords: "60 fps threshold target 16.7 ms limit",
  },
  {
    code: "N04",
    name: "Render rows",
    description:
      "Three more rows at the end of the stats panel in 3D: the GPU, the size 3D renders at with its antialiasing, and how each frame reaches the screen.",
    adjustments: [
      ["Detail", "What each row says about rendering."],
      ["Wording", "The names of the rows, such as target and route."],
    ],
    keywords: "gpu target resolution msaa route readback shared texture 3d",
  },
  {
    code: "N05",
    name: "Short stats",
    description: "The stats panel while the tweak panel is open. It keeps the graph and the first six rows, so the scene stays visible.",
    adjustments: [["Rows", "Which figures stay when space is short."]],
    keywords: "compact collapsed small nerd stats",
  },
  {
    code: "T01",
    name: "Tweak panel",
    description:
      "The panel that opens between the scene and the toolbar. It scrolls through the World, Solver and Picture sections, and 3D rendering in a 3D scene.",
    adjustments: [
      ["Height", "How much of the screen it takes from the scene, 42% now."],
      ["Density", "The gap between rows and between sections."],
    ],
    keywords: "settings sheet drawer options parameters world solver",
  },
  {
    code: "T02",
    name: "Slider row",
    description: "A name, a slider and its current value. Most changes reach the running scene at once.",
    adjustments: [
      ["Track color", "How well the track shows on the panel."],
      ["Label width", "How much of the row the name takes from the slider."],
      ["Range", "The lowest and highest value a slider allows."],
    ],
    keywords: "gravity bodies bounce friction time scale knob value number",
  },
  {
    code: "T03",
    name: "Switch row",
    description: "A tweak that is on or off. The whole row takes the tap.",
    adjustments: [
      ["Switch color", "How on and off differ."],
      ["Side", "Whether the switch stands before or after its name."],
    ],
    keywords: "toggle checkbox contact points velocities bounding boxes shadows sleep ropes cloth tear",
  },
  {
    code: "T04",
    name: "Choice row",
    description: "A tweak with a few named values side by side, such as Color by and Antialiasing.",
    adjustments: [
      ["Labels", "The names of the values."],
      ["Label width", "How much of the row the name takes from the choices."],
    ],
    keywords: "segmented color by palette speed sleep options",
  },
  {
    code: "T05",
    name: "3D rendering section",
    description:
      "Zoom, resolution, antialiasing and shadows, at the end of the tweak panel in 3D scenes only. The Android app adds a Frame route row here.",
    adjustments: [
      ["Rows", "Which rendering settings it offers."],
      ["Position", "Where the section comes in the panel."],
    ],
    keywords: "zoom resolution antialiasing msaa shadows frame route quality graphics",
    note: "Desktop version",
  },
  {
    code: "T06",
    name: "Restore defaults",
    description: "The outlined button after the last section. It returns every tweak to its default and restarts the scene.",
    adjustments: [
      ["Prominence", "Whether it is outlined, filled or plain."],
      ["Wording", "What the button says."],
    ],
    keywords: "reset settings button undo",
  },
  {
    code: "T07",
    name: "Version line",
    description:
      "The version in use at the very end of the tweak panel, with what the last check for updates found below it. Only the Android app has the button.",
    adjustments: [
      ["Wording", "What it says after a check, such as Up to date."],
      ["Position", "Where in the panel it stands."],
    ],
    keywords: "about check for updates up to date version number",
  },
  {
    code: "U01",
    name: "Update card",
    description:
      "The card over the lower edge of the scene when a new version is out. It shows the release notes and offers Update or Not now. Android only.",
    adjustments: [
      ["Position", "Where the card sits over the scene."],
      ["Notes height", "How much of the notes shows before they scroll."],
      ["Buttons", "Their wording and which one stands out."],
    ],
    keywords: "new version available banner popup release notes changelog",
  },
  {
    code: "U02",
    name: "Permission request",
    description: "The update card when Android must first allow this app to install updates. It leads to the system's settings.",
    adjustments: [["Wording", "How it explains what to turn on."]],
    keywords: "allow from this source settings install unknown apps",
  },
  {
    code: "U03",
    name: "Download progress",
    description: "The update card while the new version arrives, with a bar, the megabytes so far and a Cancel button.",
    adjustments: [
      ["Bar", "Its height and color."],
      ["Figures", "What the line under the bar says."],
    ],
    keywords: "downloading progress bar megabytes cancel",
  },
  {
    code: "U04",
    name: "Installing notice",
    description: "The update card while Android replaces the app. It has no buttons, because this step cannot be stopped.",
    adjustments: [["Wording", "How it says that the app is about to close."]],
    keywords: "installing closes reopen",
  },
  {
    code: "U05",
    name: "Confirm request",
    description: "The update card while Android asks whether to install. Ask again brings the system's question back.",
    adjustments: [["Wording", "What the title and the button say."]],
    keywords: "confirm ask again system dialog",
  },
  {
    code: "U06",
    name: "Update failure",
    description: "The update card when an update stopped. It gives the reason and offers to try again.",
    adjustments: [
      ["Wording", "How each of the seven reasons reads."],
      ["Emphasis", "How clearly it looks like a failure."],
    ],
    keywords: "error not updated failed retry try again connection",
  },
];

export function matches(entry, query, group = "") {
  if (!entry.code.startsWith(group)) return false;
  const { code, name, description, adjustments, keywords = "" } = entry;
  const text = normalize([code, groups[code[0]], name, description, ...adjustments.flat(), keywords].join(" "));
  return normalize(query)
    .split(/\s+/)
    .every((word) => text.includes(word));
}

function normalize(text) {
  return text.toLowerCase().replaceAll(/[#-]/g, " ").trim();
}
