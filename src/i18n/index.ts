import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import vi from "./vi.json";
import en from "./en.json";

const savedLang =
  typeof localStorage !== "undefined" ? localStorage.getItem("lang") : null;

i18n.use(initReactI18next).init({
  resources: {
    vi: { translation: vi },
    en: { translation: en },
  },
  lng: savedLang ?? "vi",
  fallbackLng: "en",
  interpolation: {
    escapeValue: false,
  },
});

export function setLang(lang: "vi" | "en") {
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("lang", lang);
  }
  return i18n.changeLanguage(lang);
}

export default i18n;
