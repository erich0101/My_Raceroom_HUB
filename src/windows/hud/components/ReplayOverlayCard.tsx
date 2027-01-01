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
          <div className="relative z-10 -mr-7 h-28 w-28 shrink-0 overflow-hidden rounded-full border-[3px] border-[#38bdf8]/50 bg-[#0D1117] shadow-[0_12px_32px_rgba(0,0,0,0.78)] ring-2 ring-[#0D1117]">
            <img
              src={driverAvatar}
              alt={playerName || "Piloto"}
              className="h-full w-full object-cover object-top"
            />
          </div>
        )}

        {/* Info Card beside the large round photo (original overlay style) */}
        <div
          className={`flex items-center gap-5 rounded-r-[16px] border border-[#2C3542] bg-[#0D1117]/94 py-3.5 pr-6 shadow-[0_14px_36px_rgba(0,0,0,0.7)] backdrop-blur-md ${
            driverAvatar ? "rounded-l-none pl-12" : "rounded-l-[16px] pl-5"
          }`}
        >
          {/* Driver Name + Track */}
          <div className="min-w-[230px] max-w-[350px] space-y-1">
            <div className="flex items-center gap-2.5">
              <span className="-skew-x-12 rounded-[2px] bg-[#E1251B] px-2 py-0.5 text-[10px] font-black uppercase tracking-wider text-white shadow-sm">
                <span className="inline-block skew-x-12">REPLAY</span>
              </span>
              <span className="truncate font-sans text-lg font-black uppercase italic tracking-wide text-slate-50">
                {playerName || "Piloto"}
              </span>
            </div>
            <div className="truncate font-sans text-xs font-semibold tracking-wide text-slate-300">
              {circuitText}
            </div>
          </div>

          {/* Official Brand Logo (only when available) + Car Name */}
          <div className="flex shrink-0 items-center gap-3.5 border-l border-[#2C3542] pl-5">
            {logoSrc && (
              <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg border border-white/15 bg-white/8 p-2 shadow-inner">
                <img
                  src={logoSrc}
                  alt={brandSlug ?? ""}
                  onError={() => setLogoError(true)}
                  className="h-full w-full object-contain"
                />
              </div>
            )}
            <div className="max-w-[250px]">
              <div className="truncate font-sans text-sm font-extrabold uppercase tracking-wide text-slate-100">
                {carName || "—"}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
