import { useState, type ReactNode } from 'react';
import { FlaskConical, LayoutGrid, Link2, LockKeyhole, LogOut, Truck, UserRound } from 'lucide-react';
import { Link, Navigate, NavLink, Route, Routes } from 'react-router-dom';
import { useAuth } from '../auth';
import { LanguageSwitch } from '../i18n';
import { Brand } from '../marketing/Navbar';
import Audit from './Audit';
import ExportGate from './ExportGate';
import Lab from './Lab';
import Overview from './Overview';
import Profile from './Profile';
import { ErrorNotice, usePortalCopy } from './portalUi';
import './portal.css';

const navigation = [
  { path: 'overview', label: 'overview', icon: LayoutGrid },
  { path: 'lab', label: 'lab', icon: FlaskConical, role: 'LAB_AUDITOR' },
  { path: 'export-gate', label: 'exportGate', icon: Truck, role: 'CUSTOMS_BUYER' },
  { path: 'audit', label: 'audit', icon: Link2, role: 'SECURITY_ADMIN' },
  { path: 'profile', label: 'profile', icon: UserRound },
] as const;

function ProtectedSection({ role, children }: { role: string; children: ReactNode }) {
  const { session } = useAuth();
  const { copy } = usePortalCopy();
  if (session?.role === role) return children;

  return (
    <div className="portal-card portal-denied">
      <LockKeyhole aria-hidden="true" size={26} />
      <h1>{copy.denied}</h1>
      <p>{copy.requiredRole} <strong className="mono">{role}</strong></p>
      <Link className="button button-secondary" to="/portal/overview">{copy.backToOverview}</Link>
    </div>
  );
}

export default function Portal() {
  const { copy } = usePortalCopy();
  const { session, signOut } = useAuth();
  const [signingOut, setSigningOut] = useState(false);
  const [error, setError] = useState<unknown>();

  async function logout() {
    setSigningOut(true);
    setError(undefined);
    try {
      await signOut();
    } catch (failure) {
      setError(failure);
    } finally {
      setSigningOut(false);
    }
  }

  return (
    <div className="portal-shell">
      <aside className="portal-sidebar">
        <Brand />
        <nav className="portal-nav" aria-label={copy.portal}>
          {navigation.filter((entry) => !('role' in entry) || entry.role === session?.role).map(({ path, label, icon: Icon }) => (
            <NavLink key={path} to={`/portal/${path}`}>
              <Icon aria-hidden="true" size={18} /><span>{copy[label]}</span>
            </NavLink>
          ))}
        </nav>
        <div className="portal-sidebar-user">
          <UserRound aria-hidden="true" size={18} />
          <div>
            <strong>{session?.fullName || copy.profile}</strong>
            <span className="mono">{session?.role}</span>
          </div>
        </div>
      </aside>
      <div className="portal-body">
        <header className="portal-topbar">
          <div className="portal-header-title">
            <span className="portal-lan"><span aria-hidden="true" />{copy.privateLan}</span>
            <strong>{copy.portal}</strong>
          </div>
          <div className="portal-header-actions">
            <LanguageSwitch />
            <button type="button" className="button button-secondary portal-signout" disabled={signingOut} onClick={() => void logout()}>
              <LogOut aria-hidden="true" size={17} /><span>{copy.signOut}</span>
            </button>
          </div>
        </header>
        <main id="main-content" className="portal-content">
          {error !== undefined && <ErrorNotice error={error} />}
          <Routes>
            <Route index element={<Navigate to="overview" replace />} />
            <Route path="overview" element={<Overview />} />
            <Route path="lab" element={<ProtectedSection role="LAB_AUDITOR"><Lab /></ProtectedSection>} />
            <Route path="export-gate" element={<ProtectedSection role="CUSTOMS_BUYER"><ExportGate /></ProtectedSection>} />
            <Route path="audit" element={<ProtectedSection role="SECURITY_ADMIN"><Audit /></ProtectedSection>} />
            <Route path="profile" element={<Profile />} />
            <Route path="*" element={<Navigate to="/portal/overview" replace />} />
          </Routes>
        </main>
      </div>
    </div>
  );
}
