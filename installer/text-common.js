// The texts every page of the installer shares (the skip link, the step bar, the language switch); see i18n.js.
import { addTexts } from "./i18n.js";

export const TEXTS = addTexts({
  en: {
    skip: "Skip to the content",
    nav_label: "Steps",
    nav1: "Flash",
    nav2: "Standard files",
    nav3: "Import",
    nav4: "Copy",
    nav_guide: "Export guide",
    lang_label: "Language",
  },
  de: {
    skip: "Zum Inhalt springen",
    nav_label: "Schritte",
    nav1: "Flashen",
    nav2: "Standarddateien",
    nav3: "Importieren",
    nav4: "Kopieren",
    nav_guide: "Export-Anleitung",
    lang_label: "Sprache",
  },
});
