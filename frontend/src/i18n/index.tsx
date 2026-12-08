import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import en from './en';
import mn from './mn';

type Language = 'mn' | 'en';
const dictionaries = { mn, en };
const storageKey = 'mineraproof-language';
const LanguageContext = createContext({ lang: 'mn' as Language, setLang: (_language: Language) => {}, t: mn });

export function LanguageProvider({ children }: { children: ReactNode }) {
  const [lang, setLang] = useState<Language>(() => {
    try {
      if (localStorage.getItem(storageKey) === 'en') return 'en';
    } catch {
      // Language switching still works when storage is unavailable.
    }
    return 'mn';
  });
  useEffect(() => {
    document.documentElement.lang = lang;
    try { localStorage.setItem(storageKey, lang); } catch { /* preference remains in memory */ }
  }, [lang]);
  return <LanguageContext.Provider value={{ lang, setLang, t: dictionaries[lang] }}>{children}</LanguageContext.Provider>;
}

export const useLanguage = () => useContext(LanguageContext);

export function LanguageSwitch() {
  const { lang, setLang, t } = useLanguage();
  return (
    <div className="language-switch" role="group" aria-label={t.switchLanguage}>
      <button type="button" aria-label={t.mongolian} aria-pressed={lang === 'mn'} onClick={() => setLang('mn')}>MN</button>
      <button type="button" aria-label={t.english} aria-pressed={lang === 'en'} onClick={() => setLang('en')}>EN</button>
    </div>
  );
}
