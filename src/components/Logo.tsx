import logoUrl from "../assets/logo.png";

/** MehburMC Launcher logosu (MMC bloğu ve karakter; uygulama simgesiyle aynı çizim, saydam). */
export function Logo({ className = "" }: { className?: string }) {
  return <img src={logoUrl} alt="" aria-hidden="true" draggable={false} className={className} />;
}
