import { ArrowUpRight, Database, FileCheck2, Fingerprint, GitMerge, KeyRound, Laptop, Server, ShieldCheck, Smartphone } from 'lucide-react';
import { useLanguage } from '../i18n';
import { marketing } from './copy';

const ecosystemIcons = [Smartphone, Laptop, Server];
const securityIcons = [Fingerprint, KeyRound, FileCheck2, GitMerge, Database, ShieldCheck];

export function EcosystemAndSecurity() {
  const { lang } = useLanguage();
  const copy = marketing[lang];

  return (
    <>
      <section id="ecosystem" className="mp-section mp-ecosystem" aria-labelledby="ecosystem-heading">
        <div className="wrap">
          <h2 id="ecosystem-heading">{copy.ecosystemTitle}</h2>
          <div className="mp-ecosystem-grid">
            {copy.ecosystem.map((item, i) => {
              const Icon = ecosystemIcons[i];
              return <article className="mp-client" key={item.name}>
                <span className="mp-feature-icon"><Icon size={25} strokeWidth={1.55} aria-hidden="true" /></span>
                <span className="mono mp-client-platform">{item.platform}</span>
                <h3>{item.name}</h3>
                <p>{item.text}</p>
              </article>;
            })}
          </div>
        </div>
      </section>
      <section id="security" className="mp-section mp-security" aria-labelledby="security-heading">
        <div className="wrap">
          <div className="mp-section-heading">
            <h2 id="security-heading">{copy.securityTitle}</h2>
            <a className="mp-text-link" href="https://www.nxp.com/docs/en/application-note/AN12196.pdf" target="_blank" rel="noopener noreferrer">{copy.nfcSource}<ArrowUpRight size={16} aria-hidden="true" /></a>
          </div>
          <div className="mp-security-grid">
            {copy.security.map((item, i) => {
              const Icon = securityIcons[i];
              return <article className="mp-guarantee" key={item.title}>
                <span className="mp-feature-icon"><Icon size={22} strokeWidth={1.65} aria-hidden="true" /></span>
                <div>
                  <h3>{item.title}</h3>
                  <p>{item.text}</p>
                </div>
              </article>;
            })}
          </div>
        </div>
      </section>
    </>
  );
}
