// Runs the items of a plan (import-rules.js) one after the other with the handlers below. A page
// drives it (import.html) and so does the headless check (tools/importer/folder-check.mjs).
// One item at a time, an item that fails is reported and the rest goes on.
//
// A handler is `{ async run(item, ctx) }` and returns `{ files: Map(path -> bytes), report: [...], ... }`;
// `ctx` is `{ options, encoder(), fontEncoder(), onProgress(text, done, total) }`. The rules name a
// handler (`handler: "model"`); a new kind of export needs a rule and an entry here.
import { convert, loadEncoder } from "./importer.js";
import { convertFont, loadFontEncoder } from "./fontimport.js";
import { estimateItem } from "./import-rules.js";
import { t } from "./i18n.js";
import "./text-import.js";

export const HANDLERS = {
  // a creature, the egg or an enemy: the pictures of every slot (importer.js `convert`)
  model: {
    async run(item, ctx) {
      // the files of the model by name (the loader asks for them by the names in the glTF)
      const files = new Map(item.files.map((e) => [e.name, e.file]));
      let one;
      try {
        one = await convert(files, item.entry.name, await ctx.encoder(), {
          ...ctx.options,
          model: item.params.model,
          missingTextures: item.missingTextures ?? [],
          onProgress: ctx.onProgress,
        });
      } catch (e) {
        // the data of the model is damaged or cut short, most of the time
        throw new Error(t("err_convert", { message: e?.message ?? e }));
      }
      return { files: one.files, report: one.report, previews: one.previews, missing: one.missing, mouth: one.mouth, measure: one.measure, warnings: one.warnings, model: item.params.model };
    },
  },
  // the TrueType font: the four font files (fontimport.js `convertFont`)
  font: {
    async run(item, ctx) {
      const files = new Map([[item.entry.name, item.entry.file]]);
      const one = await convertFont(files, item.params.ttf, await ctx.fontEncoder(), { onProgress: (t) => ctx.onProgress(t, 0, 1) });
      return { files: one.files, report: one.report, font: one };
    },
  },
};

/** The same wasm module is read once for all the items. */
const once = (make) => {
  let p = null;
  return () => (p ??= make());
};

/**
 * Run the ticked items. `hooks`: `start(item, i, n)`, `progress(item, text, done, total)`,
 * `done(item, out, ms)`, `fail(item, error, ms)`; all optional, all may be async.
 * `wasmUrl` is where the encoder is. Returns the result the page shows:
 * `{ files: Map, report: [...], models: [...], font, items: [{ item, ok, ms, files, bytes, estimate, error }] }`.
 * A failing item adds nothing to `files`; the others are not touched.
 */
export async function runItems(items, { options, wasmUrl = "importer.wasm", hooks = {}, handlers = HANDLERS } = {}) {
  // one module for both encoders: it is fetched and compiled once
  const instance = once(async () => (await WebAssembly.instantiateStreaming(fetch(wasmUrl))).instance);
  const encoder = once(async () => loadEncoder(await instance()));
  const fontEncoder = once(async () => loadFontEncoder(await instance()));
  const result = { files: new Map(), report: [], models: [], font: null, items: [] };
  const todo = items.filter((i) => i.checked);
  for (const [n, item] of todo.entries()) {
    const t0 = performance.now();
    const estimate = estimateItem(item, options);
    await hooks.start?.(item, n, todo.length);
    try {
      const handler = handlers[item.handler];
      if (!handler) throw new Error(t("err_no_handler", { handler: item.handler }));
      const out = await handler.run(item, {
        options,
        encoder,
        fontEncoder,
        onProgress: (text, done, total) => hooks.progress?.(item, text, done, total),
      });
      for (const [p, b] of out.files) result.files.set(p, b);
      result.report.push(...out.report);
      if (out.model) result.models.push({ name: item.entry.name, info: out.model, previews: out.previews, missing: out.missing, mouth: out.mouth, measure: out.measure, warnings: out.warnings ?? [] });
      if (out.font) result.font = out.font;
      const ms = performance.now() - t0;
      const bytes = [...out.files.values()].reduce((s, b) => s + b.length, 0);
      result.items.push({ item, ok: true, ms, files: [...out.files.keys()], bytes, estimate, warnings: item.warnings });
      await hooks.done?.(item, out, ms);
    } catch (error) {
      const ms = performance.now() - t0;
      console.error(`${item.entry.path}:`, error);
      result.items.push({ item, ok: false, ms, files: [], bytes: 0, estimate, error: error?.message ?? String(error) });
      await hooks.fail?.(item, error, ms);
    }
  }
  return result;
}
