import React, { useEffect, useState } from "react";
import { resolveBrandSlug } from "../../../shared/utils/brandLogos";

interface ReplayOverlayCardProps {
  playerName: string;
  driverAvatar: string | null;
  trackName: string;
  layoutName: string;
  carName: string;
}

export const ReplayOverlayCard: React.FC<ReplayOverlayCardProps> = ({
  playerName,
  driverAvatar,
  trackName,
  layoutName,
  carName,
}) => {
  const [logoError, setLogoError] = useState(false);
  const brandSlug = resolveBrandSlug(carName);
  const logoSrc = brandSlug && !logoError ? `/brand-logos/${brandSlug}.svg` : null;

  useEffect(() => {
    setLogoError(false);
  }, [brandSlug]);

  const circuitText =
    layoutName && layoutName.trim() && !trackName.toLowerCase().includes(layoutName.toLowerCase())
      ? `${trackName} · ${layoutName}`
      : trackName || "—";

  return (
    <div className="select-none font-mono">
      <div className="relative flex items-center">
        {/* Large Circular Driver Photo protruding alongside the card (only if real photo exists) */}
        {driverAvatar && (
          <div className="relative z-10 -mr-6 h-24 w-24 shrink-0 overflow-hidden rounded-full border-[3px] border-[#242B35] bg-[#0D1117] shadow-[0_10px_28px_rgba(0,0,0,0.75)] ring-2 ring-[#0D1117]">
            <img
              src={driverAvatar}
              alt={playerName || "Piloto"}
              className="h-full w-full object-cover object-top"
            />
          </div>
        )}

        {/* Info Card beside the large round photo (original overlay style) */}
        <div
          className={`flex items-center gap-4 rounded-r-[14px] border border-[#242B35] bg-[#0D1117]/94 py-3 pr-5 shadow-[0_12px_32px_rgba(0,0,0,0.65)] backdrop-blur-md ${
            driverAvatar ? "rounded-l-none pl-10" : "rounded-l-[14px] pl-4"
          }`}
        >
          {/* Driver Name + Track */}
          <div className="min-w-[200px] max-w-[320px] space-y-1">
            <div className="flex items-center gap-2">
              <span className="-skew-x-12 rounded-[2px] bg-[#E1251B] px-1.5 py-0.5 text-[9px] font-black uppercase tracking-wider text-white">
                <span className="inline-block skew-x-12">REPLAY</span>
              </span>
              <span className="truncate font-sans text-base font-black uppercase italic tracking-wide text-slate-100">
                {playerName || "Piloto"}
              </span>
            </div>
            <div className="truncate font-sans text-[11px] font-semibold tracking-wide text-slate-400">
              {circuitText}
            </div>
          </div>

          {/* Official Brand Logo (only when available) + Car Name */}
          <div className="flex shrink-0 items-center gap-3 border-l border-[#242B35] pl-4">
            {logoSrc && (
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md border border-white/10 bg-white/5 p-1.5">
                <img
                  src={logoSrc}
                  alt={brandSlug ?? ""}
                  onError={() => setLogoError(true)}
                  className="h-full w-full object-contain"
                />
              </div>
            )}
            <div className="max-w-[230px]">
              <div className="truncate font-sans text-xs font-extrabold uppercase tracking-wide text-slate-100">
                {carName || "—"}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
