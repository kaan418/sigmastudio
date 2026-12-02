interface LogoProps {
  size?: number;
}

/**
 * SigmaStudio Brand Mark — Matte obsidian squircle with pure warm-cream architectural Sigma.
 */
export function SigmaLogo({ size = 24 }: LogoProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-label="SigmaStudio Logo"
      style={{ display: "block", flexShrink: 0 }}
    >
      <defs>
        <linearGradient id="ss_bg" x1="0" y1="0" x2="64" y2="64" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#1D2026" />
          <stop offset="100%" stopColor="#111317" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="60" height="60" rx="14" fill="url(#ss_bg)" stroke="#2C313B" strokeWidth="1.5" />
      <path
        d="M44.5 16.5H19.5L32.8 32L19.5 47.5H44.5V41.8H41.8C41.4 43.9 40.2 44.5 37.6 44.5H26.4L37.4 31.8L26.8 19.5H37.4C40 19.5 41.2 20.1 41.6 22.2H44.5V16.5Z"
        fill="#F4F1E8"
      />
    </svg>
  );
}
