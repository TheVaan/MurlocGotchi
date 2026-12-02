// Builds a test folder for the importer from a real wow.export folder: the real files of the egg, a
// baby murloc, a grown one and a grown skin the game does not use, plus copies renamed to look like other
// creatures (a boar, a wolf) and a set of broken or useless things, to see what the importer does
// with them (tools/importer/folder-check.mjs --synthetic).
// Usage: node make-synthetic.mjs <real-export-folder> <new-folder>
// The folder holds game files of someone else: make it outside the repository.
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

export function makeSynthetic(src, dest) {
  fs.rmSync(dest, { recursive: true, force: true });
  const put = (rel, data) => {
    const target = path.join(dest, rel);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, data);
  };
  const real = (rel) => path.join(src, rel);
  // copy the files of a real folder whose names start with `prefix` (or are in `also`), a model under another name
  const copy = (from, to, { prefix = "", also = [], rename = {}, skip = [] } = {}) => {
    for (const name of fs.readdirSync(real(from))) {
      if (skip.includes(name)) continue;
      if (!name.toLowerCase().startsWith(prefix.toLowerCase()) && !also.includes(name)) continue;
      put(path.join(to, rename[name] ?? name), fs.readFileSync(path.join(real(from), name)));
    }
  };

  // what is real: the egg, one baby, one grown up, a grown up skin the game does not use (fel), the font
  copy("creature/egg", "creature/egg", { prefix: "" });
  copy("creature/murloc", "creature/murloc", { prefix: "babymurloc_murlocbabyblue", also: ["murlocbabyblue.png", "tophat.png"] });
  copy("creature/murloc2", "creature/murloc2", { prefix: "murloc2_blue", also: ["armorreflect4.png"] });
  copy("creature/murloc2", "creature/murloc2", { prefix: "murloc2_fel" });
  copy("fonts", "fonts", { prefix: "frizqt" });
  put("fonts/other.ttf", fs.readFileSync(real("fonts/frizqt__.ttf")));
  // the dueling flag (the fight icon), when the export has it
  if (fs.existsSync(real("world/generic/passivedoodads/duelingflag"))) copy("world/generic/passivedoodads/duelingflag", "world/generic/passivedoodads/duelingflag", { prefix: "" });

  // enemies: a baby murloc model under the name of a boar, a grown one as a wolf (the folder name in capitals)
  copy("creature/murloc", "creature/boar", { prefix: "babymurloc_murlocbabyblue", also: ["murlocbabyblue.png", "tophat.png"], rename: { "babymurloc_murlocbabyblue.gltf": "boar.gltf" } });
  copy("creature/murloc2", "creature/Wolf", { prefix: "murloc2_blue", also: ["armorreflect4.png"], rename: { "murloc2_blue.gltf": "WOLF.gltf" } });

  // a second egg: the same place on the card, only one can go
  copy("creature/egg", "creature/egg2", { prefix: "" });

  // a model without a rule, with files of its own that go with it
  put("creature/stag/stag.gltf", JSON.stringify({ asset: { version: "2.0" }, buffers: [{ uri: "stag.bin" }], images: [{ uri: "stag.png" }], animations: [] }));
  put("creature/stag/stag.bin", Buffer.alloc(64));
  put("creature/stag/stag_anim0-0.bin", Buffer.alloc(16));
  put("creature/stag/stag.png", Buffer.alloc(32));

  // a murloc of a color the game has not, and the old blue and black one (not in retail): ignored with the reason
  put("creature/odd/murlocgolem.gltf", "{}");
  put("creature/odd/murlocblueblack_3987167.gltf", "{}");

  // data file missing: the model cannot be made (and the others are not harmed)
  copy("creature/murloc2", "creature/broken", { prefix: "murloc2_white.gltf" });
  // not a glTF at all
  put("creature/garbage/murloc2_orange.gltf", "{ this is not json");
  // a glTF with no animation
  put("creature/empty/eggcreature01.gltf", JSON.stringify({ asset: { version: "2.0" }, buffers: [], animations: [] }));
  // a texture missing: still made, drawn grey, with a warning
  copy("creature/murloc2", "creature/notex", { prefix: "murloc2_green", skip: ["murloc2_green.png"] });
  // a data file cut short: the plan looks fine, the conversion of this one fails, the others go on
  copy("creature/murloc", "creature/trunc", { prefix: "babymurloc_murlocbabygreen", also: ["murlocbabygreen.png", "tophat.png"] });
  fs.writeFileSync(path.join(dest, "creature/trunc/babymurloc_murlocbabygreen.bin"), Buffer.alloc(100));

  // things that are no model at all
  put("sounds/hit.ogg", Buffer.alloc(40));
  put("sounds/miss.wav", Buffer.alloc(40));
  put("interface/icons/ability_rogue_ambush.png", Buffer.alloc(40));
  put("readme.txt", "notes");
  put("creature/egg/unused_texture.png", Buffer.alloc(40));
  put("creature/egg/.DS_Store", Buffer.alloc(8));
}

// a direct call (not an import): compare file URLs, which works for C:\... on Windows and for /home/... on POSIX
if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const [src, dest] = process.argv.slice(2);
  if (!src || !dest) {
    console.error("usage: node make-synthetic.mjs <real-export-folder> <new-folder>");
    process.exit(1);
  }
  makeSynthetic(src, dest);
  console.log("made", dest);
}
