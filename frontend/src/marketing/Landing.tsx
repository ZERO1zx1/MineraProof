import { ArrowDown, ArrowRight, ArrowUpRight, FileCheck2 } from 'lucide-react';
import { useEffect } from 'react';
import { Link, useLocation } from 'react-router-dom';
import { useLanguage } from '../i18n';
import { PdfVerifier } from '../verify/PdfVerifier';
import { EcosystemAndSecurity } from './EcosystemAndSecurity';
import { Brand, Navbar } from './Navbar';
import { PassportCard3D } from './PassportCard3D';
import { ProtocolSandbox } from './ProtocolSandbox';
import { marketing } from './copy';

const stats = [
  { value: '$7.62B', source: 'MICC', url: 'https://en.micc.mn/post/182184' },
  { value: '40+', source: 'Sxcoal', url: 'https://en.sxcoal.com/news/detail/1958404586075586561' },
  {
    value: '46%',
    source: 'IEA / OECD 2026',
    url: 'https://www.iea.org/files/35c00cf8-4f35-4394-9988-4eba52377c7e/Criticalmineraltraceabilityforenergyandeconomicsecurity.pdf#page=37',
  },
];

export default function Landing() {
  const { lang } = useLanguage();
  const { hash, key } = useLocation();
  const copy = marketing[lang];

  useEffect(() => {
    if (hash) document.getElementById(hash.slice(1))?.scrollIntoView();
    else window.scrollTo(0, 0);
  }, [hash, key]);

  return (
    <>
      <Navbar />
      <main id="main-content">
        <section className="mp-hero" aria-labelledby="main-title">
          <div className="wrap mp-hero-wrap">
            <div className="mp-hero-grid">
              <div className="mp-hero-copy" data-enter>
                <p className="mp-eyebrow mono"><span />{copy.heroEyebrow}</p>
                <h1 id="main-title">{copy.heroTitle}<br /><span>{copy.heroAccent}</span></h1>
                <p className="mp-hero-subtitle">{copy.heroBody}</p>
                <div className="mp-hero-actions">
                  <a className="button button-primary" href="#pdf-verifier"><FileCheck2 size={18} aria-hidden="true" />{copy.verify}<ArrowDown size={16} aria-hidden="true" /></a>
                  <a className="button button-secondary" href="#protocol">{copy.nav[1]}<ArrowRight size={16} aria-hidden="true" /></a>
                </div>
              </div>
              <PassportCard3D />
            </div>
            <div role="group" aria-label={copy.statsTitle} className="mp-stat-grid">
              {stats.map((stat, i) => <article key={stat.source} className="mp-stat">
                <div className="mp-stat-top">
                  <strong className="mono">{stat.value}</strong>
                  <a className="mp-text-link" href={stat.url} target="_blank" rel="noopener noreferrer">{stat.source}<ArrowUpRight size={14} aria-hidden="true" /></a>
                </div>
                <p>{copy.stats[i]}</p>
              </article>)}
            </div>
          </div>
        </section>
        <section id="pdf-verifier" className="mp-section mp-verify-section" aria-labelledby="verifier-heading">
          <div className="wrap">
            <div className="mp-section-heading">
              <div>
                <h2 id="verifier-heading">{copy.verifierTitle}</h2>
                <p>{copy.verifierBody}</p>
              </div>
              <Link className="mp-text-link" to="/verify">{copy.openVerifier}<ArrowUpRight size={16} aria-hidden="true" /></Link>
            </div>
            <PdfVerifier />
          </div>
        </section>
        <ProtocolSandbox />
        <EcosystemAndSecurity />
      </main>
      <footer className="mp-footer">
        <div className="wrap mp-footer-inner">
          <Brand />
          <p>{copy.footer}</p>
          <Link className="mp-text-link" to="/login">{copy.login}<ArrowUpRight size={16} aria-hidden="true" /></Link>
        </div>
      </footer>
    </>
  );
}
