const KNOWN_BRAND_SLUGS: Array<{ match: string; slug: string }> = [
  { match: "ASTON MARTIN", slug: "astonmartin" },
  { match: "PORSCHE", slug: "porsche" },
  { match: "BMW", slug: "bmw" },
  { match: "AUDI", slug: "audi" },
  { match: "FERRARI", slug: "ferrari" },
  { match: "MCLAREN", slug: "mclaren" },
  { match: "LAMBORGHINI", slug: "lamborghini" },
  { match: "NISSAN", slug: "nissan" },
  { match: "FORD", slug: "ford" },
  { match: "CHEVROLET", slug: "chevrolet" },
  { match: "HONDA", slug: "honda" },
  { match: "ACURA", slug: "acura" },
  { match: "MAZDA", slug: "mazda" },
  { match: "VOLKSWAGEN", slug: "volkswagen" },
  { match: "VW ", slug: "volkswagen" },
  { match: "VOLVO", slug: "volvo" },
  { match: "BENTLEY", slug: "bentley" },
  { match: "OPEL", slug: "opel" },
  { match: "PEUGEOT", slug: "peugeot" },
  { match: "RENAULT", slug: "renault" },
  { match: "CITROEN", slug: "citroen" },
  { match: "CITROËN", slug: "citroen" },
  { match: "SEAT", slug: "seat" },
  { match: "SKODA", slug: "skoda" },
  { match: "ŠKODA", slug: "skoda" },
  { match: "SUBARU", slug: "subaru" },
  { match: "TOYOTA", slug: "toyota" },
  { match: "HYUNDAI", slug: "hyundai" },
  { match: "KTM", slug: "ktm" },
  { match: "BUGATTI", slug: "bugatti" },
  { match: "MASERATI", slug: "maserati" },
  { match: "MINI", slug: "mini" },
];

export function resolveBrandSlug(carName: string): string | null {
  const upper = carName.trim().toUpperCase();
  if (!upper) return null;
  for (const entry of KNOWN_BRAND_SLUGS) {
    if (upper.startsWith(entry.match) || upper.includes(` ${entry.match}`)) {
      return entry.slug;
    }
  }
  return null;
}
