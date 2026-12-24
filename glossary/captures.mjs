// How to photograph each entry of site/entries.js. `node refresh.mjs --help` lists the commands.
// The scenes are in examples/screenshots.rs, and boxes are in points of their window.

const ui = "src/ui.rs";
const painter = "src/painter.rs";
const updates = "src/update.rs";
const setups = "src/scene.rs";

const scene = (name) => `desktop/${name}`;
const box = (x, y, width, height) => ({ x, y, width, height });

// The area between the bars in a window 560 and one 422 points high.
const short = { target: box(0, 113, 412, 386), padding: 0 };
const low = { target: box(0, 113, 412, 248), padding: 0 };
// The whole area on a phone.
const phone = { target: box(0, 113, 412, 718), padding: 0 };
// The lower part of a phone's screen, with the update card.
const card = box(12, 600, 388, 219);

export default {
  root: new URL("..", import.meta.url),
  scenes: { desktop: ["just", "screenshots"] },
  scale: 2,
  fps: 30,

  captures: {
    B01: { source: ui, scene: scene("pile"), target: box(4, 4, 404, 105), spotlight: true },
    B02: { source: ui, scene: scene("pile"), target: box(12, 8, 83, 44), spotlight: true },
    B03: { source: ui, scene: scene("solid"), target: box(103, 8, 297, 44), spotlight: true },
    B04: { source: ui, scene: scene("pile"), target: box(12, 60, 388, 44), spotlight: true },
    B05: { source: ui, scene: scene("solid"), target: box(59, 62, 108, 40), spotlight: true },
    B06: { source: ui, scene: scene("pile"), target: box(4, 835, 404, 53), spotlight: true },
    B07: { source: ui, scene: scene("pile"), target: box(12, 839, 175, 44), spotlight: true },
    B08: { source: ui, scene: scene("pile"), target: box(192, 841, 124, 40), spotlight: true },
    B09: { source: ui, scene: scene("paused"), target: box(192, 841, 40, 40), spotlight: true },
    B10: { source: ui, scene: scene("stats-short"), target: box(318, 841, 82, 40), spotlight: true },
    B11: { source: ui, scene: scene("tooltip"), target: box(230, 780, 130, 104) },

    S01: { source: [painter, setups], scene: scene("pile"), ...phone },
    S02: { source: ["src/stage.rs", "src/camera.rs"], scene: scene("solid"), ...phone },
    S03: { source: painter, scene: scene("pile"), target: box(255, 617, 34, 32), spotlight: true },
    S04: { source: setups, scene: scene("pyramid"), ...short },
    S05: { source: setups, scene: scene("galton"), ...phone },
    S06: { source: setups, scene: scene("chains"), ...short },
    S07: { source: setups, scene: scene("ragdolls"), ...short },
    S08: { source: [setups, "src/worlds/rapier2d.rs"], scene: scene("jelly"), ...short },
    S09: { source: setups, scene: scene("heap"), ...low },
    S10: { source: setups, scene: scene("swing"), ...low, seconds: 4, poster: 0.3 },
    S11: { source: setups, scene: scene("dominoes"), ...low },
    S12: { source: setups, scene: scene("bridge"), ...low },
    S13: { source: [ui, "src/lab.rs"], scene: scene("starting"), target: box(100, 440, 212, 64) },
    S14: { source: [setups, "src/worlds/rapier3d.rs"], scene: scene("cloth"), ...low },

    G01: { source: ["src/lab.rs", "src/sim.rs"], scene: scene("grab"), ...low, seconds: 3, poster: 0.35 },
    G02: { source: ["src/lab.rs", "src/sim.rs"], scene: scene("pour"), ...low, seconds: 3, poster: 0.45 },
    G03: { source: ["src/lab.rs", "src/sim.rs"], scene: scene("blast"), ...low, seconds: 4, poster: 0.27 },
    G04: { source: ["src/lab.rs", "src/camera.rs"], scene: scene("orbit"), ...low, seconds: 4, poster: 0.5 },
    G05: { source: ["src/sim.rs", "src/worlds/rapier3d.rs"], scene: scene("rip"), ...low, seconds: 4, poster: 0.3 },
    G06: { source: "src/sim.rs", scene: scene("snap"), ...low, seconds: 4, poster: 0.3 },

    M01: { source: painter, scene: scene("pull"), target: box(230, 150, 180, 108) },
    M02: { source: painter, scene: scene("ring"), ...short },
    M03: { source: [painter, "src/lab.rs"], scene: scene("flash"), ...short },
    M04: { source: "src/palette.rs", scene: scene("speed"), ...short },
    M05: { source: "src/palette.rs", scene: scene("sleep"), ...short },
    M06: { source: painter, scene: scene("contacts"), target: box(0, 251, 412, 248), padding: 0 },
    M07: { source: painter, scene: scene("velocities"), ...short },
    M08: { source: painter, scene: scene("bounds"), target: box(0, 251, 412, 248), padding: 0 },

    N01: { source: [ui, "src/stats.rs"], scene: scene("stats"), target: box(12, 121, 276, 224) },
    N02: { source: [ui, "src/stats.rs"], scene: scene("stats"), target: box(20, 129, 260, 34), spotlight: true },
    N03: { source: ui, scene: scene("stats-solid"), target: box(20, 129, 260, 34), spotlight: true },
    N04: { source: ui, scene: scene("stats-solid"), target: box(20, 337, 260, 42), spotlight: true },
    N05: { source: ui, scene: scene("stats-short"), target: box(12, 121, 276, 140), spotlight: true },

    T01: { source: ui, scene: scene("tweaks"), target: box(0, 456, 412, 375), padding: 0 },
    T02: { source: ui, scene: scene("tweaks"), target: box(12, 536, 388, 40), spotlight: true },
    T03: { source: ui, scene: scene("tweaks-end"), target: box(12, 579, 388, 40), spotlight: true },
    T04: { source: ui, scene: scene("tweaks-end"), target: box(12, 523, 388, 44), spotlight: true },
    T05: { source: ui, scene: scene("tweaks-solid"), target: box(12, 514, 388, 208) },
    T06: { source: ui, scene: scene("tweaks-end"), target: box(12, 741, 140, 40), spotlight: true },
    T07: { source: updates, scene: scene("current"), target: box(12, 779, 388, 40), spotlight: true },

    U01: { source: updates, scene: scene("update"), target: card },
    U02: { source: updates, scene: scene("permission"), target: card },
    U03: { source: updates, scene: scene("downloading"), target: card },
    U04: { source: updates, scene: scene("installing"), target: card },
    U05: { source: updates, scene: scene("confirming"), target: card },
    U06: { source: updates, scene: scene("failed"), target: card },
  },
};
