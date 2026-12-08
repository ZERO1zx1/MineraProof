import '@fontsource-variable/inter';
import '@fontsource-variable/jetbrains-mono';
import './styles.css';
import { lazy, StrictMode, Suspense, useEffect } from 'react';
import { createRoot } from 'react-dom/client';
import { BrowserRouter, Link, Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { useAuth, useSessionMonitor } from './auth';
import { LanguageProvider, useLanguage } from './i18n';
import Login from './login/Login';
import Landing from './marketing/Landing';
import { Navbar } from './marketing/Navbar';
import { PdfVerifier } from './verify/PdfVerifier';

const Portal = lazy(() => import('./portal/Portal'));

function VerifyPage() {
  const { t } = useLanguage();
  return (
    <>
      <Navbar />
      <main id="main-content" className="wrap utility-page" data-enter>
        <header className="utility-heading">
          <h1>{t.verify}</h1>
          <p className="page-description">{t.verifyDescription}</p>
        </header>
        <PdfVerifier />
      </main>
    </>
  );
}

function NotFound() {
  const { t } = useLanguage();
  return (
    <>
      <Navbar />
      <main id="main-content" className="wrap utility-page" data-enter>
        <h1>{t.notFound}</h1>
        <Link to="/" className="button button-primary">{t.backHome}</Link>
      </main>
    </>
  );
}

function ProtectedPortal() {
  const { session } = useAuth();
  const { pathname, search } = useLocation();
  if (!session) return <Navigate to="/login" replace state={{ returnTo: `${pathname}${search}` }} />;
  return <Suspense><Portal /></Suspense>;
}

function App() {
  const { t } = useLanguage();
  const { pathname, hash } = useLocation();
  useSessionMonitor();
  useEffect(() => {
    if (!hash) window.scrollTo(0, 0);
  }, [pathname, hash]);
  useEffect(() => {
    const label = pathname === '/verify' ? t.verify : pathname === '/login' ? t.login :
      pathname.startsWith('/portal') ? t.portal : '';
    document.title = label ? `${label} | MineraProof` : 'MineraProof';
  }, [pathname, t]);
  return (
    <>
      <a className="skip-link" href="#main-content">{t.skip}</a>
      <Routes>
        <Route path="/" element={<Landing />} />
        <Route path="/verify" element={<VerifyPage />} />
        <Route path="/login" element={<Login />} />
        <Route path="/portal/*" element={<ProtectedPortal />} />
        <Route path="*" element={<NotFound />} />
      </Routes>
    </>
  );
}

const root = document.getElementById('root');
if (!root) throw new Error('Missing application mount point');
createRoot(root).render(
  <StrictMode>
    <BrowserRouter>
      <LanguageProvider><App /></LanguageProvider>
    </BrowserRouter>
  </StrictMode>,
);
