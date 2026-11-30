# Export guide: murlocs, egg and font from World of Warcraft for MurlocGotchi

This guide is for players who built their own device and want to replace the placeholder figures with pictures of their own. It describes **wow.export 0.2.21** (Windows); in other versions names and buttons may differ. The same guide is on the installer site (`export-guide.html`). It is the English version of `docs/EXPORT-ANLEITUNG.md` (German): the two documents say the same.

## In short

MurlocGotchi also runs without any of this: every picture has a hand-drawn placeholder figure. If you own World of Warcraft, you can replace them with the murlocs, the egg and the font from your own game. The installer takes you through the setup in four steps: 1 Flash, 2 Standard files to the card, 3 Import, 4 Copy. This guide prepares **step 3** and describes step 4 at the end. The steps for your own pictures:

1. **Export (this guide):** with the program wow.export you put murlocs, egg and font into a folder on your computer.
2. **Import (step 3):** on the “Import” page of the installer you pick this whole folder. The page converts the models into small picture sequences for the display.
3. **Copy (step 4):** the finished files go over the USB cable to the SD card in the device, after the standard files (step 2) are already there.

None of this is required. What you do not export stays the placeholder.

## What you need

- **A WoW installation on this computer.** A client that contains the murloc models is enough; it is tested with the Retail client. With Classic clients single models or colors may be missing. wow.export reads the files straight from the game folder, the game does not have to run.
- **wow.export** (free, see below) and **Chrome or Edge** for the importer.
- **Some space and time:** the export of all models is about 30 MB. The first start of wow.export loads a file list from the internet and therefore needs a connection; after that it also works offline.

## What is wow.export, and where do you get it?

wow.export is a free program by third parties (Kruithne, Marlamin and contributors, MIT license). It reads the files of your own WoW installation and saves models, pictures and fonts in common formats. It is **not** part of MurlocGotchi and is **not** offered or shipped here. Only download it from the official project page:

- Project page: [kruithne.net/wow.export](https://www.kruithne.net/wow.export/)
- Source code and downloads: [github.com/Kruithne/wow.export](https://github.com/Kruithne/wow.export)

## Your files stay with you

- The export lies on your hard disk. Neither wow.export nor the importer sends game files anywhere.
- The importer runs **in your browser**: it only reads the folder locally. When you pick the folder, Chrome may ask “Upload files to this site?” – that is just the usual wording of the browser, nothing is uploaded.
- Do not pass the exported files on and do not upload them anywhere. They belong to Blizzard (see “Legal”).

## Setting up wow.export (once)

1. Download wow.export from the project page and start it (`wow.export.exe`).
2. On the start screen choose **Open Local Installation (Recommended)** and give the WoW folder, that is the folder that holds `_retail_` (or `_classic_era_`) and the file `.build.info`, for example `C:\Program Files (x86)\World of Warcraft`. Not the subfolder `_retail_` itself.
3. On the **Select Build** screen choose the client whose files you want to use (for example Retail). The first time, wow.export loads lists and reads the game storage; this takes a few minutes. After that you see the tabs at the top (**Models**, **Textures**, **Fonts** …).
4. **Check the settings:** at the top right of the bar (next to the question mark) open the menu and choose **Manage Settings**. There:
   - **Export Directory:** the folder the export goes to. The default is `C:\Users\<name>\wow.export`. A path without spaces is best. This is exactly the folder you will pick in the importer later.
   - **Load Model Skins (Requires Restart):** must be **Enable** (it is by default). Without it there is no list of colors. After a change restart wow.export.
   - All other settings can stay as they are (also “Enable Shared Textures”). Save with **Apply**.

## What has to be exported (the list)

Everything in the table you search for in the **Models** tab (the font in the **Fonts** tab) in the input field above the list. One export per row. **Nothing is required**; the more you export, the more real figures the game has.

| What | Search term (field “Filter models…”) | Model in the list | Skin in the “Skins” list | Required? | Result file in the export folder |
|---|---|---|---|---|---|
| Egg | `eggcreature` | `creature/egg/eggcreature.m2` | `eggcreature01` | recommended | `eggcreature01.gltf` |
| Baby murloc, blue | `babymurloc` | `creature/murloc/babymurloc.m2` | `murlocbabyblue` | optional | `babymurloc_murlocbabyblue.gltf` |
| Baby murloc, green | as above | as above | `murlocbabygreen` | optional | `babymurloc_murlocbabygreen.gltf` |
| Baby murloc, orange | as above | as above | `murlocbabyorange` | optional | `babymurloc_murlocbabyorange.gltf` |
| Baby murloc, pink | as above | as above | `murlocbabypink` | optional | `babymurloc_murlocbabypink.gltf` |
| Baby murloc, purple | as above | as above | `murlocbabypurple` | optional | `babymurloc_murlocbabypurple.gltf` |
| Baby murloc, white | as above | as above | `murlocbabywhite` | optional | `babymurloc_murlocbabywhite.gltf` |
| Baby murloc, gray | as above | as above | an entry with `gray` or `grey`, if the list has one | optional | name with `gray` or `grey` |
| Baby murloc, black | `murlocbabyblueblack` | `creature/murlocbabyblueblack/murlocbabyblueblack.m2` | the first entry | optional | `murlocbabyblueblack….gltf` (often with a number) |
| Adult, green | `murloc` | `creature/murloc/murloc.m2` | `sahauginskin` (no color in the name) | optional | `murloc_sahauginskin.gltf` |
| Adult, blue | as above | as above | `sahauginskinblue` | optional | `murloc_sahauginskinblue.gltf` |
| Adult, orange | as above | as above | `sahauginskinorange` | optional | `murloc_sahauginskinorange.gltf` |
| Adult, white | as above | as above | `sahauginskinwhite` | optional | `murloc_sahauginskinwhite.gltf` |
| Adult, gray | as above | as above | `sahauginskingray` | optional | `murloc_sahauginskingray.gltf` |
| Adult, black | `murlocblueblack` | `creature/murlocblueblack/murlocblueblack.m2` | the first entry | optional | `murlocblueblack_<number>.gltf` |
| Enemy boar | `boar` | `creature/boar/boar.m2` | any entry | optional | `boar….gltf` |
| Enemy wolf | `wolf` | `creature/wolf/wolf.m2` | any entry | optional | `wolf….gltf` |
| Enemy kobold | `kobold` | `creature/kobold/kobold.m2` | any entry | optional | `kobold….gltf` |
| Enemy crab | `crab` | `creature/crab/crab.m2` | any entry | optional | `crab….gltf` |
| Enemy spider | `spider` | `creature/spider/spider.m2` | any entry | optional | `spider….gltf` |
| Font (**Fonts** tab) | `frizqt` | `fonts/frizqt__.ttf` | not applicable | optional (otherwise the built-in font) | `frizqt__.ttf` |
| Fight icon (dueling flag, a world object) | `duelingflag` | `world/generic/passivedoodads/duelingflag/duelingflag.m2` | not applicable (if the list shows entries, the first one) | optional (otherwise the hand-drawn crossed-swords icon) | `duelingflag.gltf` |

Notes on the table:

- **Where the files go:** wow.export puts them in a folder that follows the model path: the egg to `creature/egg/`, the murlocs to `creature/murloc/`, `creature/murlocblueblack/` and so on, the font to `fonts/`, the flag to `world/generic/passivedoodads/duelingflag/`. Every `.gltf` comes with a `.bin`, several `_anim….bin` and the `.png` textures.
- **The skin is the color.** In the “Skins” list (right sidebar) every model has several entries, for example `murlocbabyblue (1234)`: first the name, then a number in brackets. Each export uses exactly **one** skin, so you make a separate export for every color.
- **Tested** is the export of the rows egg, six baby colors (blue, green, orange, pink, purple, white), five adults (green, blue, orange, white, gray) and the black adult. The black baby, a gray baby and the enemies are derived from the names in the game but not yet tried with a real export. The enemies have only been tested with renamed murlocs so far; with real animals single animations may be missing (that picture then stays the placeholder).
- **Pink and purple adults** are not known to WoW in the data we have seen. For a pink or purple murloc as an adult the game then draws the gray color.
- **The small extra pictures** in the export (`shockwave1.png`, `waterblobs1.png`, `tophat.png`, `armorreflect4.png`, `sahauginreflect.png`) belong to the models and are harmless. The flag brings two particle textures (`partrock.png`, `dust2b.png`); the importer does not need them and lists them under “Ignored”.

### Which names the importer understands

The page sorts the models by the file name of the `.gltf` (upper and lower case do not matter):

- **Murloc:** “murloc” is in the name. If “baby” is in it, it is a baby, otherwise an adult. The **color** is the rest of the name when you leave out “murloc”, “baby”, “sahaugin”, “skin” and numbers: `blue`, `green`, `orange`, `pink`, `purple`, `white`, `gray`, `black`. Also valid are `grey` (= gray) and `blueblack` (= black, the color is guessed as black, the page notes that). If nothing is left (`murloc_sahauginskin`), the adult is green.
- **Egg:** the name is `eggcreature` with digits (`eggcreature01`).
- **Enemy:** “boar”, “wolf”, “kobold”, “crab” or “spider” is in the name or in the name of the folder.
- **Fight icon:** the name of the `.gltf` starts with `duelingflag` or the folder is called `duelingflag`. It becomes `icons/afight.mgi`, the picture of the fight button.
- **Font:** every `.ttf` file; `frizqt__.ttf` takes priority.

### What is the least that makes sense

Egg, one baby and one adult in the **same** color (for example blue) and the font. The game only hatches baby colors whose pictures are on the card; if an adult lacks the color of the pet, it takes a substitute color (blue, green, orange and white stay, pink and purple become gray) and, if that is missing too, the first one that exists.

## Step by step: the export settings once, in the “Models” tab

You only have to do this once; wow.export remembers it.

1. Click the **Models** tab at the top.
2. In the right sidebar under the heading **Export**:
   - Tick **Textures** (on by default). Without textures the murloc turns gray.
   - Leave **Texture Alpha** on.
   - Tick **Export animations**. **It is off by default** and only appears once the format glTF is chosen and a model is selected. Without animations the importer cannot do anything.
3. At the bottom right is the export button. Next to it sits a small **arrow**: click it and choose **Export glTF** (the default is **Export OBJ**, which does not work; the importer does not understand **Export GLB** yet either). After that the button itself says “Export glTF”.
4. In the sidebar under **Preview**, **Auto Preview** must be ticked (it is by default): only then does the “Skins” list show the colors of the model you just selected.

## Step by step: a murloc (each color separately)

The example is the blue baby; do the same for all the other rows of the table.

1. In the **Models** tab type `babymurloc` into the **Filter models…** field.
2. Click `creature/murloc/babymurloc.m2` in the list. The model appears in the preview on the right, and the **Skins** list in the sidebar fills.
3. In **Skins** click the entry `murlocbabyblue (…)`. The preview now shows the blue murloc. Check that the color is right and the model is not black or gray.
4. Click the **Export glTF** button. A message with the progress runs at the bottom; wait until it is done.
5. For the next color of the same model just choose another entry in **Skins** and export again. For the adult type `murloc` into the filter and choose `creature/murloc/murloc.m2` (not `murloc2`, `murlocice` and the others).

**Important:** choose the skin before you export, and do not click another model in between. The chosen skin only applies to the model that is in the preview right now.

### The egg

The same way with the filter `eggcreature`, the model `creature/egg/eggcreature.m2` and the entry `eggcreature01`. (The model `eggcreature_white` is a different egg that the importer does not need.)

### The enemies (optional)

The same way with the filters `boar`, `wolf`, `kobold`, `crab` and `spider` and the models from the table. Any skin per animal is enough.

### The dueling flag (optional)

The picture of the fight button: filter `duelingflag`, model `world/generic/passivedoodads/duelingflag/duelingflag.m2` (a world object, not a creature), with **Export animations** and **Export glTF** as for the murlocs. The importer makes a single still picture of it (the flag with the crossed swords, seen from the side); the “Stand” clip has to be in the export.

## Step by step: the font

1. Click the **Fonts** tab at the top.
2. Type `frizqt` into the **Filter fonts…** field and click `fonts/frizqt__.ttf`.
3. Click **Export Selected** at the bottom. The file ends up as `fonts/frizqt__.ttf` in the export folder.

## What the export folder looks like afterwards

Right-click in the list and **Open export directory**, or open `C:\Users\<name>\wow.export` in the Explorer:

```
wow.export/
  creature/
    egg/
      eggcreature01.gltf        (+ .bin and .png)
    murloc/
      babymurloc_murlocbabyblue.gltf       (+ .bin, many _anim….bin)
      murloc_sahauginskinblue.gltf
      murlocbabyblue.png, sahauginskinblue.png …   (the textures)
    murlocblueblack/
      murlocblueblack_<number>.gltf
  fonts/
    frizqt__.ttf
  world/
    generic/
      passivedoodads/
        duelingflag/
          duelingflag.gltf      (+ .bin and .png)
```

Every `.gltf` comes with a `.bin`, several `_anim….bin` (the animations) and at least one `.png` (the texture). The importer finds them itself; they may lie in the same folder or in a neighboring one. The folder names do not matter, only the file names count.

## Import

1. Open the **Import** page in the installer (step 3).
2. **Choose folder…** and pick the **whole** export folder (`wow.export`), or drag the folder onto the page. Not a single subfolder.
3. The page shows a table **Found**: every recognized model with a tick, plus the number of files, estimated size and duration. What the page does not need is folded away under **Ignored** with the reason.
4. **Import all selected** starts the conversion. The page stays usable, every element shows its status. Depending on the computer this takes seconds to a few minutes (for comparison: all 14 elements of a real export in about 4 seconds on a computer without a graphics card). Afterwards you see preview pictures.
5. You can leave the options above the table (**Accessories**, **Battle animations**) off; the game does not need them yet.

## Copy to the device (step 4)

1. Device on the computer over USB, the game must be running.
2. The **standard files** (step 2 on the start page, “Copy files via USB”) must be on the card **before**; otherwise sounds, icons and backgrounds are missing, and if they came only after your files, they would overwrite your own pictures again.
3. On the “Import” page click the button **Copy to the card via USB**. The files replace the standard figures of the same name.
4. Wait: all eleven models together are about 7 MB and take about 160 seconds. The device checks every file and restarts at the end.

Alternatively there are **Save as ZIP** and **Write to a folder**; you only need them if you can write the card yourself.

## What happens if something is missing?

Nothing breaks. For everything that is missing the game takes the placeholder:

| Missing | Consequence |
|---|---|
| a model, a color, an enemy | That picture stays the hand-drawn placeholder figure. The game only hatches baby colors that are on the card; an adult without a matching color gets the substitute color. |
| a single animation in the model (for example “Stun”) | Only that picture stays a placeholder; the report names it (“Not in the model, stays the placeholder”). |
| the egg | The game shows the placeholder egg. |
| the dueling flag | The fight button shows the hand-drawn crossed-swords icon. |
| a texture | The model is drawn gray; the page warns (“Texture missing”). |
| the font | The built-in font (capital letters only). |
| the SD card altogether | The game runs with plain shapes. |

## Common problems

- **The murloc is gray or black.** **Textures** was off during the export, or the `.png` does not lie next to the model. Check that every `.gltf` has a matching `.png` in the folder, and export the model again with **Textures** on. The importer warns with “Texture missing (drawn grey)”.
- **The animation is missing / “no fitting clip in the model”.** **Export animations** was off during the export, or you chose **OBJ** instead of **glTF**. Make up for it (section “Step by step: the export settings once”) and export again. The importer skips `.obj`, `.glb` and `.blp` files with a note.
- **The “Skins” list is empty.** “Load Model Skins” is off in the settings (then restart wow.export), or the preview has not loaded the model yet: wait a moment, check **Auto Preview**.
- **The color is recognized wrongly / “Murloc with an unknown color”.** The importer only knows the eight colors and the spellings from “Which names the importer understands”. Rename the `.gltf` (only this file; it points to its `.bin` and `.png` itself), for example to `murloc_sahauginskingray.gltf`.
- **Two models take the same place.** Of two eggs, two fonts or two models of the same stage and color only the first is ticked. If you tick the other one, the first one is unticked.
- **The page finds nothing.** You probably picked a subfolder or exported as OBJ. Pick the whole export folder.
- **The preview in wow.export is black or empty.** Usually a graphics problem of wow.export: restart the program and choose the model again; the support page of wow.export helps further.
- **The importer does not start or does not copy.** Copying and folder picking only work in Chrome or Edge on a computer.

## Legal

- You need your **own copy** of World of Warcraft. The files from your installation are only meant for your **personal use** on your own device.
- MurlocGotchi is a private fan project. It is **not affiliated with Blizzard Entertainment and not endorsed by Blizzard**. World of Warcraft, the names of the figures and related trademarks belong to Blizzard Entertainment or their respective owners.
- **This project contains no files from the game.** The installer only ships hand-drawn placeholders. Exported models, pictures and fonts stay on your computer (and on the SD card device you use yourself); do not pass them on, do not upload them and do not put them into a repository.
- wow.export is an independent program by third parties with its own license; its terms apply to its use.

## Checklist before importing

- [ ] wow.export shows the wanted **Export Directory** under **Manage Settings**.
- [ ] In the **Models** tab: **Textures** on, **Export animations** on, button set to **Export glTF**.
- [ ] Egg, baby and adult colors exported (each color its own export, skin chosen beforehand).
- [ ] Optional: enemies, the dueling flag `duelingflag` and the font `frizqt__.ttf` (**Fonts** tab).
- [ ] The export folder holds a `.bin` and a `.png` for every `.gltf`.
- [ ] On the “Import” page you picked the **whole** export folder; the “Found” table shows ticks for all the elements you want.
- [ ] First the standard files (step 2), then your own files (step 4) copied over USB.
