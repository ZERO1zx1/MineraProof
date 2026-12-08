import { Fingerprint, Layers3, Nfc, Rotate3D, ShieldCheck, Waves } from 'lucide-react';
import { useState, type PointerEvent } from 'react';
import { useLanguage } from '../i18n';
import { marketing } from './copy';

export function PassportCard3D() {
  const { lang } = useLanguage();
  const copy = marketing[lang];
  const [flipped, setFlipped] = useState(false);

  function tilt(event: PointerEvent<HTMLButtonElement>) {
    if (event.pointerType === 'touch' || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const target = event.currentTarget;
    const bounds = target.getBoundingClientRect();
    const x = (event.clientX - bounds.left) / bounds.width - 0.5;
    const y = (event.clientY - bounds.top) / bounds.height - 0.5;
    target.style.setProperty('--tilt-x', `${y * -17}deg`);
    target.style.setProperty('--tilt-y', `${x * 19}deg`);
    target.style.setProperty('--shine-x', `${50 + x * 100}%`);
    target.style.setProperty('--shine-y', `${50 + y * 100}%`);
  }

  function resetTilt(event: PointerEvent<HTMLButtonElement>) {
    event.currentTarget.style.removeProperty('--tilt-x');
    event.currentTarget.style.removeProperty('--tilt-y');
    event.currentTarget.style.removeProperty('--shine-x');
    event.currentTarget.style.removeProperty('--shine-y');
  }

  return (
    <div className="mp-passport-stage">
      <div className="mp-stage-corner mp-stage-top-left" aria-hidden="true" />
      <div className="mp-stage-corner mp-stage-bottom-right" aria-hidden="true" />
      <button type="button" className="mp-passport-trigger" aria-label={
        flipped ? `${copy.flipFront} · COSE_Sign1 <200B · HCE AID`
          : `${copy.flipBack} · NTAG 424 DNA · ${copy.passportContract} MP-DEMO-026`
      } onPointerMove={tilt} onPointerLeave={resetTilt} onClick={() => setFlipped(!flipped)}>
        <span className="mp-passport-tilt">
          <span className={`mp-passport-flip${flipped ? ' is-flipped' : ''}`}>
            <span className="mp-passport-face mp-passport-front" aria-hidden="true">
              <span className="mp-card-top">
                <span className="mp-card-brand"><Layers3 size={18} /> MineraProof</span>
                <span className="mp-card-sample">{copy.passportVisual}</span>
              </span>
              <span className="mp-card-grid">
                <span>
                  <span className="mp-card-title">{copy.passport}</span>
                  <span className="mp-card-meta">{copy.passportContract}</span>
                  <span className="mp-card-id mono">MP-DEMO-026</span>
                </span>
                <span className="mp-card-chip" aria-hidden="true"><Fingerprint size={28} strokeWidth={1.2} /></span>
              </span>
              <span className="mp-card-bottom mono"><Nfc size={19} /> NTAG 424 DNA</span>
            </span>
            <span className="mp-passport-face mp-passport-back" aria-hidden="true">
              <span className="mp-card-top">
                <span className="mp-card-brand"><Layers3 size={18} /> MineraProof</span>
                <span className="mp-card-sample">{copy.passportVisual}</span>
              </span>
              <span className="mp-card-grid">
                <span>
                  <span className="mp-card-title">{copy.passportSealed}</span>
                  <span className="mp-card-id mono">COSE_Sign1 &lt;200B</span>
                </span>
                <span className="mp-card-chip"><ShieldCheck size={27} strokeWidth={1.25} /></span>
              </span>
              <span className="mp-card-bottom mono"><Waves size={19} /> HCE AID</span>
            </span>
          </span>
        </span>
      </button>
      <div className="mp-stage-hint"><Rotate3D size={15} aria-hidden="true" /> {flipped ? copy.flipFront : copy.flipBack}</div>
    </div>
  );
}
