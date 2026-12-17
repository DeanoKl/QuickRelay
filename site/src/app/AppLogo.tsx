/** The app's own logo, copied from `src/components/QuickRelayLogo.tsx` so the replica's brand mark is
 *  identical rather than a redrawing. */
export function AppLogo({ size = 28 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
      style={{ flexShrink: 0 }}
    >
      <rect x="2" y="2" width="60" height="60" rx="14" fill="#0E1116" stroke="#2A313C" strokeWidth="3" />
      <path
        d="M14 18C14 15.7909 15.7909 14 18 14H46C48.2091 14 50 15.7909 50 18V38C50 40.2091 48.2091 42 46 42H30L20 50V42H18C15.7909 42 14 40.2091 14 38V18Z"
        stroke="var(--accent-cyan, #22D3EE)"
        strokeWidth="3.5"
        strokeLinejoin="round"
      />
      <path
        d="M27 23L34 28L27 33"
        stroke="var(--accent-cyan, #22D3EE)"
        strokeWidth="3.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M36 23L43 28L36 33"
        stroke="#F59E0B"
        strokeWidth="3.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
