import { USE_MOCK } from "./api/client";
import { PaperCheck } from "./components/PaperCheck";
import { AuditPage } from "./pages/AuditPage";
import { FundPage } from "./pages/FundPage";
import { HomePage } from "./pages/HomePage";
import { ProjectPage } from "./pages/ProjectPage";
import { VerifyPage } from "./pages/VerifyPage";
import { useRoute } from "./router";
import SfsAssistant from "./sfs/SfsAssistant";

// Working name — change here and in index.html.
export const PLATFORM_NAME = "Evidence Hub";
export const TAGLINE = "Verify the research. Fund the science. Preserve the evidence.";

const NAV = [
  { path: "/", label: "Home" },
  { path: "/audit", label: "Audit a PDF" },
  { path: "/paper", label: "Check a DOI" },
  { path: "/verify", label: "Verify" },
  { path: "/fund", label: "Fund" },
  { path: "/sfs", label: "SFS assistant", tag: "Ready" },
];

export default function App() {
  const route = useRoute();
  const project = /^\/project\/([\w-]+)$/.exec(route);
  const active = project ? "/audit" : NAV.find((n) => n.path !== "/" && route.startsWith(n.path))?.path ?? "/";
  const isSfs = route.startsWith("/sfs");

  return (
    <div className="flex h-screen flex-col bg-paper text-ink">
      <header className="flex shrink-0 items-stretch gap-x-8 border-b-[1.5px] border-ink px-4 sm:px-6">
        <a href="#/" className="flex shrink-0 items-center gap-3 py-3">
          <svg width="30" height="30" viewBox="0 0 30 30" aria-hidden="true">
            <rect width="30" height="30" fill="var(--color-signal)" />
            <path d="M8 15.5l4.5 4.5L22 10" fill="none" stroke="#fff" strokeWidth="3.2" strokeLinecap="square" />
          </svg>
          <span className="display-m hidden text-[19px] whitespace-nowrap sm:inline">{PLATFORM_NAME}</span>
        </a>
        <nav className="flex min-w-0 items-stretch gap-5 overflow-x-auto [scrollbar-width:none] sm:gap-6">
          {NAV.map((n) => (
            <a
              key={n.path}
              href={`#${n.path}`}
              aria-current={active === n.path ? "page" : undefined}
              className={`flex shrink-0 items-center border-b-[3px] pt-[3px] text-[15px] font-medium whitespace-nowrap transition-colors ${active === n.path ? "border-ink text-ink" : "border-transparent text-mute hover:text-ink"}`}
            >
              {n.label}
              {n.tag && <span className="ml-2 bg-ink px-1.5 py-px text-[11px] font-semibold text-paper">{n.tag}</span>}
            </a>
          ))}
        </nav>
        <div className="ml-auto hidden items-center gap-3 text-[13px] text-mute xl:flex">
          {USE_MOCK && <span className="bg-wash px-2 py-0.5 font-semibold text-ink">Mock data</span>}
          <span>Open models, deployable on your own servers</span>
        </div>
      </header>

      <main className={`min-h-0 flex-1 ${isSfs ? "" : "overflow-y-auto"}`}>
        {isSfs ? <SfsAssistant />
          : project ? <ProjectPage id={project[1]} />
          : route.startsWith("/audit") ? <AuditPage />
          : route.startsWith("/paper") ? <PaperCheck />
          : route.startsWith("/verify") ? <VerifyPage />
          : route.startsWith("/fund") ? <FundPage />
          : <HomePage />}
      </main>
    </div>
  );
}
