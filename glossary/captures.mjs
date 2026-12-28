// How to photograph each entry of site/entries.js. `node refresh.mjs --help` lists the commands.
// The scenes are in examples/screenshots.rs, and boxes are in points of their window.

const scene = (name) => `desktop/${name}`;
const box = (x, y, width, height) => ({ x, y, width, height });
const code = (path, ...lines) => lines.map((line) => `src/${path}.rs#${line}`);
const ui = (...lines) => code("ui", ...lines);
const setup = (...lines) => code("scene", ...lines);
const painter = (...lines) => code("painter", ...lines);
const score = (...lines) => code("score", ...lines);
const updates = (...lines) => code("update", "pub fn view(", ...lines);

// The area between the bars in a window 560 and one 422 points high.
const short = { target: box(0, 113, 412, 386), padding: 0 };
const low = { target: box(0, 113, 412, 248), padding: 0 };
// The whole area on a phone.
const phone = { target: box(0, 113, 412, 718), padding: 0 };
// The lower part of a phone's screen, with the update card.
const card = box(12, 600, 388, 219);

const spaces = box(12, 71, 388, 44);
const engines = box(224, 8, 176, 44);

export default {
  root: new URL("..", import.meta.url),
  scenes: { desktop: ["just", "screenshots"] },
  scale: 2,
  fps: 30,

  // The theme, and the height of every control.
  shared: ui("pub fn init(", "const TARGET"),

  screens: {
    "2D scene": { scene: scene("pile"), parts: { B03: box(270, 8, 130, 44), B05: box(272, 10, 62, 40), B10: box(318, 841, 82, 40) } },
    "3D scene": {
      scene: scene("solid"),
      parts: { B01: box(8, 8, 396, 46), B03: engines, S10: box(98, 248, 232, 376) },
    },
    "Grabbing a body": { scene: scene("pull") },
    "Holding a blast": { scene: scene("ring"), parts: { M02: box(64, 242, 284, 257) } },
    "Nerd stats": { scene: scene("stats"), parts: { B10: box(318, 841, 82, 40) } },
    "Nerd stats in 3D": { scene: scene("stats-solid"), parts: { S09: box(88, 460, 274, 236) } },
    Tweaks: { scene: scene("stats-short") },
    "Tweaks, scrolled to the end": { scene: scene("current") },
    "Tweaks in 3D": {
      scene: scene("tweaks-solid"),
      parts: { T06: box(12, 741, 140, 40), T07: box(12, 798, 84, 24) },
    },
    "Driving, with a recorder": { scene: scene("stick"), parts: { R01: box(318, 779, 82, 40) } },
    "A replay": { scene: scene("replay") },
    Paused: { scene: scene("paused") },
    "First start of 3D": { scene: scene("starting") },
    "Update offered": { scene: scene("update") },
    "Aiming in a game": { scene: scene("siege") },
    "Golf, aiming": { scene: scene("golf") },
    "Flying in space": {
      scene: scene("space"),
      parts: { P01: box(6, 119, 400, 28), G07: box(8, 650, 173, 173) },
    },
    "Flying with depth": { scene: scene("flight"), parts: { P01: box(6, 119, 400, 28), G07: box(8, 650, 173, 173) } },
    "Punching a car": { scene: scene("punch-hit"), parts: { P06: box(12, 676, 366, 88), R04: box(12, 781, 388, 40) } },
    "Driving along a road": { scene: scene("road-far"), parts: { P01: box(6, 119, 400, 28), G07: box(12, 600, 164, 164) } },
    "A level won": { scene: scene("won") },
    "Tilting a maze": { scene: scene("labyrinth"), parts: { P01: box(6, 119, 400, 28) } },
  },

  captures: {
    B01: { source: ui("fn header("), scene: scene("pile"), target: box(8, 8, 396, 46), spotlight: true },
    B02: { source: ui("fn scene_sheet("), scene: scene("menu"), target: spaces, spotlight: true },
    B03: { source: ui("let engines = segments("), scene: scene("solid"), target: engines, spotlight: true },
    B04: {
      source: [...ui("fn scene_sheet("), ...setup("pub fn name(self)")],
      scene: scene("menu-games"),
      target: box(0, 61, 412, 596),
      spotlight: true,
    },
    B05: { source: ui("fn segments<"), scene: scene("solid"), target: box(226, 10, 62, 40), spotlight: true },
    B06: { source: ui("fn toolbar("), scene: scene("pile"), target: box(8, 840, 396, 44), spotlight: true },
    B07: { source: ui("let picker = segments("), scene: scene("pile"), target: box(12, 839, 175, 44), spotlight: true },
    B08: {
      source: ui("let button = |id", ".child(if self.paused {", "IconName::StepForward", "IconName::RotateCcw"),
      scene: scene("pile"),
      target: box(198, 841, 112, 40),
      spotlight: true,
    },
    B09: { source: ui(".child(if self.paused {"), scene: scene("paused"), target: box(200, 847, 24, 28), spotlight: true },
    B10: {
      source: ui("let button = |id", "IconName::Activity", "IconName::SlidersHorizontal"),
      scene: scene("stats-short"),
      target: box(318, 841, 82, 40),
      spotlight: true,
    },
    B11: {
      source: ui(".tooltip(Tooltip::text(name))"),
      scene: scene("tooltip"),
      target: box(293, 842, 91, 11),
      spotlight: true,
    },
    B12: {
      source: [...ui("fn scene_sheet("), ...setup("pub fn engines(self)"), ...code("lab", "pub fn open(")],
      scene: scene("menu-dimmed"),
      target: box(12, 173, 190, 40),
      spotlight: true,
    },

    S01: {
      source: [...painter("pub fn scene("), ...setup("fn arena("), ...code("palette", "const BODIES", "const BACKDROP")],
      scene: scene("pile"),
      ...phone,
    },
    S02: {
      source: [
        ...code("stage", "pub fn new(gpu"),
        ...code("camera", "impl Default for Orbit", "pub fn new("),
        ...code("sim", "pub fn view("),
        ...setup("fn floor("),
      ],
      scene: scene("solid"),
      ...phone,
    },
    S03: {
      source: painter("spokes.line(", "spokes.paint("),
      scene: scene("pile"),
      target: box(261, 624, 16, 16),
      spotlight: true,
    },
    S04: { source: setup("fn pyramid("), scene: scene("pyramid"), ...short },
    S05: { source: setup("fn galton("), scene: scene("galton"), ...phone },
    S06: { source: setup("fn chains("), scene: scene("chains"), ...short },
    S07: { source: setup("fn ragdoll("), scene: scene("ragdolls"), ...short },
    S08: {
      source: [...setup("Self::Jelly => {"), ...code("worlds/rapier2d", "fn soften(")],
      scene: scene("jelly"),
      ...short,
    },
    S09: { source: setup("Self::Heap => {", "pub fn solid_body("), scene: scene("heap"), ...low },
    S10: { source: setup("fn wrecking("), scene: scene("swing"), ...low, seconds: 4, poster: 0.3 },
    S11: { source: setup("fn dominoes("), scene: scene("dominoes"), ...low },
    S12: { source: setup("fn bridge("), scene: scene("bridge"), ...low },
    S13: { source: ui("fn notice("), scene: scene("starting"), target: box(158, 462, 96, 20), spotlight: true },
    S14: {
      source: [...setup("fn cloth("), ...code("worlds/rapier3d", "fn hang("), ...code("stage", "fn fabric(")],
      scene: scene("cloth"),
      ...low,
    },
    S15: {
      source: [...setup("fn tank("), ...painter("if let Some(water) = self.sim.water()"), ...code("worlds/box2d", "fn step(")],
      scene: scene("tank"),
      ...short,
    },
    S16: {
      source: [...setup("fn breeze(", "fn flag("), ...code("worlds/rig", "pub fn breeze(")],
      scene: scene("breeze"),
      ...short,
    },
    S17: {
      source: [
        ...setup("fn car(", "pub fn tall("), ...code("sim", "fn right(", "pub fn behind(", "pub fn view("),
        ...code("lab", "fn trail(", "fn stow("), ...code("worlds/rig", "fn drive(", "pub fn targets("),
        "src/scene/truck.rs", "src/stage/truck/suspension.rs",
        "src/stage/truck.rs", "src/stage/truck/body.rs", "src/stage/truck/mesh.rs",
        "src/stage/truck/wheel.rs", "src/stage/light.rs",
      ],
      scene: scene("truck"),
      target: box(0, 389, 412, 248),
      padding: 0,
    },
    S18: { source: [...setup("fn walker("), ...code("worlds/rig", "pub fn stride(")], scene: scene("walker"), ...low },
    S19: { source: [...setup("fn arm("), ...code("sim", "fn tug(")], scene: scene("arm"), ...low },
    S20: {
      source: [...setup("fn pool("), ...code("stage", "fn furnish("), ...code("worlds/box3d", "fn work(")],
      scene: scene("pool"),
      ...low,
    },
    S21: {
      source: [...setup("fn flags(", "fn flag("), ...code("worlds/rig", "pub fn wind(")],
      scene: scene("flags"),
      ...low,
    },
    S22: { source: [...setup("fn pulleys("), ...code("sim", "pub fn ropes(")], scene: scene("pulleys"), ...low },
    S23: {
      source: ["src/scene/machine.rs", "src/works.rs", "src/painter/props.rs", ...code("lab", "fn stow(")],
      scene: scene("machine"),
      ...phone,
      seconds: 37,
      poster: 0.19,
    },
    S24: {
      source: [
        "src/scene/contraption.rs",
        "src/works.rs",
        ...code("stage", "fn furnish(", "fn clump("),
        ...code("lab", "fn stow("),
      ],
      scene: scene("contraption"),
      ...phone,
      seconds: 21,
      poster: 0.53,
    },
    S25: { source: ["src/games/siege.rs"], scene: scene("powder"), ...phone, seconds: 7, poster: 0.31 },
    S26: { source: ["src/games/golf.rs"], scene: scene("putt"), ...phone, seconds: 8, poster: 0.28 },
    S27: { source: ["src/games/tower.rs"], scene: scene("stacking"), ...phone, seconds: 16, poster: 0.9 },
    S28: { source: ["src/games/space.rs", "src/stage/sky.rs"], scene: scene("voyage"), ...phone, seconds: 18, poster: 0.55 },
    S29: { source: ["src/games/flight.rs", "src/stage/sky.rs"], scene: scene("sortie"), ...phone, seconds: 20, poster: 0.62 },
    S30: { source: ["src/games/labyrinth.rs", "src/games/tray.rs"], scene: scene("rolling"), ...phone, seconds: 21, poster: 0.3 },
    S31: { source: ["src/games/dice.rs", "src/games/tray.rs", "src/stage/die.rs", "src/stage/light.rs"], scene: scene("shaking"), ...phone, seconds: 9, poster: 0.13 },
    S32: { source: ["src/games/fold.rs"], scene: scene("folding"), ...phone, seconds: 10, poster: 0.25 },
    S33: { source: ["src/games/hourglass.rs"], scene: scene("sand"), ...phone, seconds: 16, poster: 0.4 },
    S34: { source: ["src/games/pinball.rs"], scene: scene("flipping"), ...phone, seconds: 16, poster: 0.4 },
    S35: { source: ["src/games/race.rs", "src/games/race/driver.rs", "src/games/race/track.rs"], scene: scene("racing"), ...phone, seconds: 24, poster: 0.6 },
    S36: { source: ["src/games/span.rs", "src/games/span/plan.rs", "src/games/span/model.rs"], scene: scene("crossing"), ...phone, seconds: 15, poster: 0.72 },
    S37: { source: ["src/games/construction.rs", "src/games/kit.rs", "src/stage/kit.rs"], scene: scene("building"), ...phone, seconds: 17, poster: 0.2 },
    S38: { source: ["src/games/workshop.rs", "src/games/kit.rs", "src/stage/kit.rs"], scene: scene("tinkering"), ...phone, seconds: 15, poster: 0.25 },
    S39: { source: ["src/games/gadgets/mod.rs", "src/games/gadgets/levels.rs", "src/games/gadgets/parts.rs", "src/games/gadgets/run.rs", "src/stage/models.rs"], scene: scene("reaction"), ...phone, seconds: 11, poster: 0.2 },
    S40: { source: ["src/games/parking/mod.rs", "src/games/parking/cab.rs", "src/games/parking/drive.rs", "src/games/parking/lots.rs", "src/stage/semi/mod.rs", "src/painter/cab.rs"], scene: scene("docking"), ...phone, seconds: 24, poster: 0.35 },
    S41: {
      source: ["src/games/elevators/mod.rs", "src/games/elevators/desk.rs", "src/panel.rs", "src/stage/highrise/mod.rs"],
      scene: scene("lifting"),
      ...phone,
      seconds: 20,
      poster: 0.3,
    },
    S42: {
      source: [
        "src/games/crash/mod.rs",
        "src/games/crash/plan.rs",
        "src/crumple/car.rs",
        "src/crumple/drive.rs",
        "src/crumple/health.rs",
        "src/crumple/lattice.rs",
        "src/crumple/make.rs",
        "src/stage/wreck/mod.rs",
        "src/stage/wreck/skin.rs",
        "src/stage/wreck/glass.rs",
        "src/stage/wreck/props.rs",
      ],
      scene: scene("crashing"),
      ...phone,
      seconds: 11,
      poster: 0.45,
    },
    S43: { source: [...code("games/crash/toys", "impl Arm {", "impl Post {", "const FIST: "), ...code("stage/wreck/machine", "fn glove(")], scene: scene("punching"), ...phone, seconds: 9, poster: 0.25 },
    S44: { source: [...code("games/crash/toys", "impl Crane {", "const BALL: "), ...code("stage/wreck/machine", "fn ball(")], scene: scene("swinging"), ...phone, seconds: 9, poster: 0.45 },
    S45: { source: [...code("games/crash/toys", "const MALLET: "), ...code("stage/wreck/machine", "fn mallet(")], scene: scene("hammering"), ...phone, seconds: 9, poster: 0.35 },
    S46: { source: [...code("games/crash/toys", "impl Cannon {", "const SHOTS: "), ...code("stage/wreck/machine", "fn cannon(")], scene: scene("firing"), ...phone, seconds: 9, poster: 0.35 },
    S47: { source: [...code("games/crash/toys", "impl Drop {", "pub const HEIGHTS: "), ...code("stage/wreck/machine", "fn magnet(")], scene: scene("dropping"), ...phone, seconds: 9, poster: 0.4 },
    S48: { source: [...code("games/crash/toys", "impl Press {"), ...code("stage/wreck/machine", "pub fn part(")], scene: scene("crushing"), ...phone, seconds: 9, poster: 0.55 },
    S49: { source: ["src/games/crash/road.rs", "src/stage/wreck/street.rs"], scene: scene("strolling"), ...phone, seconds: 13, poster: 0.6 },
    S50: { source: ["src/games/crash/plan.rs", "src/stage/wreck/props.rs"], scene: scene("leaping"), ...phone, seconds: 11, poster: 0.55 },
    S51: { source: [...code("games/crash/toys", "impl Winch {", "pub const TONNES: "), ...code("stage/wreck/machine", "fn winch(", "fn clamp(")], scene: scene("winching"), ...phone, seconds: 13, poster: 0.35 },
    S52: { source: [...code("games/crash/toys", "impl Stack {"), ...code("stage/wreck/machine", "fn weight("), "src/crumple/light.rs"], scene: scene("crushing-stack"), ...phone, seconds: 17, poster: 0.9 },
    S53: { source: [...code("games/crash/toys", "impl Rush {", "pub const SPEEDS: "), "src/crumple/light.rs"], scene: scene("piling"), ...phone, seconds: 9, poster: 0.7 },
    S54: { source: ["src/games/crash/bomb.rs", "src/crumple/blast.rs", "src/stage/wreck/flame.rs", ...code("stage/wreck/machine", "fn grenade(")], scene: scene("exploding-both"), ...phone, seconds: 13, poster: 0.68 },
    S55: { source: ["src/games/side/car.rs", "src/games/side/tumbler.rs"], scene: scene("tumbling"), ...phone, seconds: 9, poster: 0.42 },
    S56: { source: ["src/games/side/factory.rs"], scene: scene("shredding"), ...phone, seconds: 10, poster: 0.46 },
    S57: { source: ["src/games/side/skijump.rs"], scene: scene("jumping"), ...phone, seconds: 9, poster: 0.45 },
    S58: { source: ["src/games/side/bridge.rs"], scene: scene("collapsing"), ...phone, seconds: 9, poster: 0.45 },
    S59: { source: ["src/games/side/slingshot.rs"], scene: scene("flinging"), ...phone, seconds: 9.5, poster: 0.40 },
    S60: { source: ["src/games/side/seesaw.rs"], scene: scene("catapulting"), ...phone, seconds: 9, poster: 0.40 },
    S61: { source: ["src/games/side/shaft.rs"], scene: scene("compacting"), ...phone, seconds: 9, poster: 0.45 },
    S62: { source: ["src/games/side/plow.rs"], scene: scene("plowing"), ...phone, seconds: 9, poster: 0.42 },
    S63: {
      source: [
        ...code("games/crash/toys", "pub const LAUNCHES", "pub struct Launch"),
        ...code("stage/wreck/props", "fn cliff("),
      ],
      scene: scene("cliffing"),
      ...phone,
      seconds: 9,
      poster: 0.45,
    },
    S64: {
      source: [
        ...code("games/crash/side", "pub const BELTS", "pub struct Shredder"),
      ],
      scene: scene("shredder-clip"),
      ...phone,
      seconds: 9,
      poster: 0.48,
    },
    S65: {
      source: [
        ...code("games/crash/side", "pub const LIPS", "pub struct Alpine"),
      ],
      scene: scene("alpine-clip"),
      ...phone,
      seconds: 9,
      poster: 0.42,
    },
    S66: {
      source: [
        ...code("games/crash/side", "pub struct Span", "pub struct Viaduct"),
      ],
      scene: scene("viaduct-clip"),
      ...phone,
      seconds: 9,
      poster: 0.48,
    },
    S67: {
      source: [
        ...code("games/crash/side", "pub const SLING_ANGLES", "pub struct Catapult"),
      ],
      scene: scene("catapult-clip"),
      ...phone,
      seconds: 9,
      poster: 0.40,
    },
    S68: {
      source: [
        ...code("games/crash/side", "pub const ANVIL_HEIGHTS", "pub struct Lever"),
      ],
      scene: scene("lever-clip"),
      ...phone,
      seconds: 9,
      poster: 0.42,
    },
    S69: {
      source: [
        ...code("games/crash/side", "pub struct Paddle", "pub struct Chute"),
      ],
      scene: scene("chute-clip"),
      ...phone,
      seconds: 9,
      poster: 0.45,
    },
    S70: {
      source: [
        ...code("games/crash/side", "pub const RAM_SPEEDS", "pub struct Ram"),
      ],
      scene: scene("ram-clip"),
      ...phone,
      seconds: 9,
      poster: 0.42,
    },

    G01: {
      source: [...code("lab", "pub fn press("), ...code("sim", "pub fn grab(", "fn tug(")],
      scene: scene("grab"),
      ...low,
      seconds: 3,
      poster: 0.35,
    },
    G02: {
      source: [...code("lab", "pub fn press(", "pub fn drag("), ...code("sim", "pub fn spawn(")],
      scene: scene("pour"),
      ...low,
      seconds: 3,
      poster: 0.45,
    },
    G03: {
      source: [...code("lab", "const CHARGE", "fn charge("), ...code("sim", "pub fn reach(", "pub fn blast(")],
      scene: scene("blast"),
      ...low,
      seconds: 4,
      poster: 0.27,
    },
    G04: {
      source: [...code("camera", "pub fn turn("), ...code("lab", "pub fn drag(")],
      scene: scene("orbit"),
      ...low,
      seconds: 4,
      poster: 0.5,
    },
    G05: {
      source: code("worlds/rapier3d", "const TEAR", "const SCRAP", "fn hang(", "fn tow("),
      scene: scene("rip"),
      ...low,
      seconds: 4,
      poster: 0.3,
    },
    G06: {
      source: [...code("sim", "fn snap("), ...setup("const CHAIN")],
      scene: scene("snap"),
      ...low,
      seconds: 4,
      poster: 0.3,
    },
    G07: {
      source: [...painter("pub fn stick("), ...code("lab", "const STICK: ", "const STICK_SIZES: ", "pub fn stick(", "fn lean(", "fn steer("), ...code("sim", "pub fn lean(")],
      scene: scene("stick"),
      target: box(8, 650, 173, 173),
      spotlight: true,
    },

    G08: { source: code("games/crash/mod", "fn tap("), scene: scene("crash-close"), ...phone },
    G09: { source: "src/games/crash/place.rs", scene: scene("shifting"), ...phone, seconds: 6, poster: 0.5 },
    M01: {
      source: painter("if let Some([body, finger])"),
      scene: scene("pull"),
      target: box(317, 177, 25, 46),
      spotlight: true,
    },
    M02: {
      source: [...painter("for shock in shocks {"), ...code("lab", "let growing =")],
      scene: scene("ring"),
      ...short,
    },
    M03: {
      source: [...painter("for shock in shocks {"), ...code("lab", "let flashes =", "const FLASH")],
      scene: scene("flash"),
      ...short,
    },
    M04: { source: code("palette", "const HEAT", "const FASTEST"), scene: scene("speed"), ...short },
    M05: { source: code("palette", "const ASLEEP", "const AWAKE"), scene: scene("sleep"), ...short },
    M06: {
      source: painter("if self.tweaks.contacts {"),
      scene: scene("contacts"),
      target: box(0, 251, 412, 248),
      padding: 0,
    },
    M07: { source: painter("if self.tweaks.velocities {"), scene: scene("velocities"), ...short },
    M08: {
      source: painter("if self.tweaks.bounds {", "fn frame("),
      scene: scene("bounds"),
      target: box(0, 251, 412, 248),
      padding: 0,
    },
    M09: {
      source: [...painter("pub fn signs("), ...code("camera", "pub fn bearing("), ...code("games/flight", "fn look(")],
      scene: scene("flight"),
      ...phone,
    },

    M10: { source: code("stage/wreck/skin", "if frame.strain {"), scene: scene("crash-strain"), ...phone },
    M11: { source: code("stage/wreck/mod", "fn bone("), scene: scene("crash-xray"), ...phone },
    M12: { source: code("crumple/lattice", "fn hinge("), scene: scene("punch-after"), ...phone },
    P01: { source: score("pub fn score("), scene: scene("won"), target: box(6, 119, 400, 28), spotlight: true },
    P02: { source: score("if let Some(hint) = hud.hint"), scene: scene("siege"), target: box(24, 778, 364, 37), spotlight: true },
    P03: { source: [...score("fn card("), ...code("records", "pub fn enter(")], scene: scene("won"), target: box(12, 652, 388, 167), spotlight: true },
    P04: { source: score("pub fn level_picker("), scene: scene("golf"), target: box(10, 840, 170, 44), spotlight: true },
    P07: { source: [...code("games/crash/mod", "fn panel("), "src/crumple/health.rs"], scene: scene("crash-report"), target: box(0, 415, 412, 416), spotlight: true },
    P08: { source: [...code("games/crash/mod", "fn garage("), "src/crumple/make.rs"], scene: scene("crash-vehicle"), target: box(0, 415, 412, 416), spotlight: true },
    P06: { source: score("fn deck("), scene: scene("span-plan"), target: box(10, 732, 270, 90), spotlight: true },
    P05: {
      source: [...painter("game.trace("), ...code("games/siege", "fn trace("), ...code("games/golf", "fn trace("), ...code("games/flight", "fn trace(")],
      scene: scene("siege"),
      target: box(148, 280, 76, 290),
      spotlight: true,
    },

    R01: { source: ui("Tape::Off => bar.child("), scene: scene("record"), target: box(12, 779, 82, 40), spotlight: true },
    R02: {
      source: [...ui("Tape::Recording(seconds) => bar"), ...code("sim", "const TAPE")],
      scene: scene("recording"),
      target: box(12, 779, 216, 40),
      spotlight: true,
    },
    R03: {
      source: ui("Tape::Playing { at, steps, dt } => {"),
      scene: scene("replay"),
      target: box(12, 779, 388, 40),
      spotlight: true,
    },

    R04: { source: [...ui("fn reeler("), ...code("games/crash/tape", "const LONG")], scene: scene("rewinding"), ...phone, seconds: 8, poster: 0.3 },
    N01: { source: ui("fn nerd_stats(", "fn figures("), scene: scene("stats"), target: box(12, 121, 276, 252), spotlight: true },
    N02: {
      source: [...ui("fn graph("), ...code("stats", "const REFRESH", "pub const GRAPH")],
      scene: scene("stats"),
      target: box(20, 129, 260, 34),
      spotlight: true,
    },
    N03: {
      source: ui("let middle = point(", "Bounds::new(middle"),
      scene: scene("stats-solid"),
      target: box(20, 129, 260, 34),
      spotlight: true,
    },
    N04: { source: ui("fn figures("), scene: scene("stats-solid"), target: box(20, 372, 260, 35), spotlight: true },
    N05: { source: ui("fn figures("), scene: scene("stats-short"), target: box(12, 121, 276, 168), spotlight: true },

    T01: { source: ui("fn tweak_sheet("), scene: scene("stats-short"), target: box(0, 456, 412, 375), padding: 0 },
    T02: { source: ui("fn slider_row("), scene: scene("stats-short"), target: box(12, 536, 388, 40), spotlight: true },
    T03: { source: ui("let flip ="), scene: scene("current"), target: box(12, 559, 388, 40), spotlight: true },
    T04: {
      source: ui("fn row(", "fn segments<"),
      scene: scene("current"),
      target: box(12, 503, 388, 44),
      spotlight: true,
    },
    T05: { source: ui("let mut render = vec!["), scene: scene("tweaks-solid"), target: box(12, 514, 388, 208), spotlight: true },
    T06: {
      source: ui('button("defaults"', "pub fn button("),
      scene: scene("current"),
      target: box(12, 721, 140, 40),
      spotlight: true,
    },
    T07: {
      source: code("update", "pub fn about("),
      scene: scene("current"),
      target: box(12, 779, 388, 40),
      spotlight: true,
    },

    U01: { source: updates("State::Available(_) => Card {"), scene: scene("update"), target: card },
    U02: { source: updates("State::Permission(_) => card("), scene: scene("permission"), target: card },
    U03: { source: updates("State::Downloading { done, .. } => Card {"), scene: scene("downloading"), target: card },
    U04: { source: updates("State::Installing(_) => card("), scene: scene("installing"), target: card },
    U05: { source: updates("State::Confirming(_) => card("), scene: scene("confirming"), target: card },
    U06: { source: updates("State::Failed(_, reason) => card("), scene: scene("failed"), target: card },
  },
};
