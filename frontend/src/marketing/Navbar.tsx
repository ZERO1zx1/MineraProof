import { ArrowUpRight, Layers3, Menu, X } from 'lucide-react';
import { useRef, useState } from 'react';
import { Link } from 'react-router-dom';
import { LanguageSwitch, useLanguage } from '../i18n';
import { marketing } from './copy';
import './marketing.css';

const sections = ['pdf-verifier', 'protocol', 'ecosystem', 'security'];

export function Brand({ onNavigate }: { onNavigate?: () => void }) {
  return (
    <Link className="mp-brand" to="/" aria-label="MineraProof" onClick={onNavigate}>
      <span className="mp-brand-mark" aria-hidden="true"><Layers3 size={17} strokeWidth={2.25} /></span>
      <span>Minera<span className="mp-brand-accent">Proof</span></span>
    </Link>
  );
}

export function Navbar() {
  const { lang } = useLanguage();
  const copy = marketing[lang];
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const close = () => setOpen(false);

  return (
    <header className="mp-nav" onKeyDown={(event) => {
      if (event.key === 'Escape' && open) {
        close();
        toggle.current?.focus();
      }
    }}>
      <div className="wrap mp-nav-inner">
        <Brand onNavigate={close} />
        <nav aria-label={copy.navigation} className="mp-nav-links">
          {sections.map((section, index) => <Link key={section} to={`/#${section}`}>{copy.nav[index]}</Link>)}
        </nav>
        <div className="mp-nav-actions">
          <LanguageSwitch />
          <Link className="button button-secondary mp-nav-verify" to="/verify">{copy.verify}</Link>
          <Link className="button button-primary mp-nav-login" to="/login">{copy.login}<ArrowUpRight size={15} aria-hidden="true" /></Link>
          <button ref={toggle} type="button" className="mp-menu-toggle" aria-expanded={open} aria-controls="public-mobile-menu" aria-label={open ? copy.closeMenu : copy.menu} onClick={() => setOpen(!open)}>
            {open ? <X size={21} /> : <Menu size={21} />}
          </button>
        </div>
      </div>
      <nav id="public-mobile-menu" hidden={!open} className="mp-mobile-menu wrap" aria-label={copy.navigation}>
        {sections.map((section, index) => <Link key={section} onClick={close} to={`/#${section}`}>{copy.nav[index]}</Link>)}
        <Link className="button button-secondary" to="/verify" onClick={close}>{copy.verify}</Link>
        <Link className="button button-primary" to="/login" onClick={close}>{copy.login}<ArrowUpRight size={15} aria-hidden="true" /></Link>
      </nav>
    </header>
  );
}
