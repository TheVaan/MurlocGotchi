// The texts around the export guide (export-guide.html) in English and German; see i18n.js. The guide itself
// is two documents (docs/EXPORT-GUIDE.en.md and docs/EXPORT-ANLEITUNG.md), see tools/installer/make-guide.mjs.
import { addTexts } from "./i18n.js";

export const TEXTS = addTexts({
  en: {
    page_title: "Export guide for MurlocGotchi",
    cta_import: "On to the importer",
    cta_back: "Back to the installer",
  },
  de: {
    page_title: "Export-Anleitung für MurlocGotchi",
    cta_import: "Weiter zum Importer",
    cta_back: "Zurück zum Installer",
  },
});
