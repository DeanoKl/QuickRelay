import type { AnchorHTMLAttributes, ButtonHTMLAttributes, ReactNode } from "react";
import { IconArrowRight } from "./Icons";

type Variant = "primary" | "secondary" | "quiet";
type Size = "sm" | "md" | "lg";

type CommonProps = {
  variant?: Variant;
  size?: Size;
  block?: boolean;
  /** Adds the arrow that nudges on hover. */
  arrow?: boolean;
  icon?: ReactNode;
  children: ReactNode;
  className?: string;
};

const KIT_FILLED = "ui-press ui-focus";
const KIT_SURFACE = "ui-press ui-press--on-dark ui-focus";

function classes(variant: Variant, size: Size, block: boolean, className?: string) {
  return [
    "btn",
    `btn--${variant}`,
    size !== "md" ? `btn--${size}` : "",
    block ? "btn--block" : "",
    // The interaction kit owns press, bloom, hover brightness and focus ring.
    variant === "secondary" ? KIT_SURFACE : variant === "primary" ? `${KIT_FILLED} ui-press--on-dark` : "ui-dim ui-focus",
    className ?? "",
  ]
    .filter(Boolean)
    .join(" ");
}

type ButtonLinkProps = CommonProps & AnchorHTMLAttributes<HTMLAnchorElement>;

/** A link styled as a key: used for every in-page or external call to action. */
export function ButtonLink({ variant = "primary", size = "md", block, arrow, icon, children, className, ...rest }: ButtonLinkProps) {
  return (
    <a className={classes(variant, size, Boolean(block), className)} {...rest}>
      {icon}
      <span>{children}</span>
      {arrow && <IconArrowRight className="btn__arrow" size={16} />}
    </a>
  );
}

type ButtonProps = CommonProps & ButtonHTMLAttributes<HTMLButtonElement>;

export function Button({ variant = "secondary", size = "md", block, arrow, icon, children, className, type = "button", ...rest }: ButtonProps) {
  return (
    <button type={type} className={classes(variant, size, Boolean(block), className)} {...rest}>
      {icon}
      <span>{children}</span>
      {arrow && <IconArrowRight className="btn__arrow" size={16} />}
    </button>
  );
}

/** Small square button for icons only. Requires an accessible name via aria-label. */
export function IconButton({
  label,
  children,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string; children: ReactNode }) {
  return (
    <button
      type="button"
      aria-label={label}
      className={["icon-btn", KIT_SURFACE, className ?? ""].filter(Boolean).join(" ")}
      {...rest}
    >
      {children}
    </button>
  );
}
