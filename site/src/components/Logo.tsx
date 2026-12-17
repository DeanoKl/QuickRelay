type LogoProps = {
  size?: number;
  className?: string;
};

/**
 * The app mark: a chat bubble with two chevrons, one cyan, one amber, copied
 * from the app's `QuickRelayLogo.tsx` geometry.
 */
export function Logo({ size = 28, className }: LogoProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
      focusable="false"
      className={className}
    >
      <rect x="2" y="2" width="60" height="60" rx="14" fill="var(--canvas)" stroke="var(--line)" strokeWidth="3" />
      <path
        d="M14 18C14 15.7909 15.7909 14 18 14H46C48.2091 14 50 15.7909 50 18V38C50 40.2091 48.2091 42 46 42H30L20 50V42H18C15.7909 42 14 40.2091 14 38V18Z"
        stroke="var(--accent)"
        strokeWidth="3.5"
        strokeLinejoin="round"
      />
      <path d="M27 23L34 28L27 33" stroke="var(--accent)" strokeWidth="3.5" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M36 23L43 28L36 33" stroke="var(--amber)" strokeWidth="3.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
